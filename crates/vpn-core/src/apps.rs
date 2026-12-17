//! Список приложений для раздельного туннелирования: фильтрация процессов и иконки.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::killswitch::ps_quote;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessEntry {
    pub name: String,
    pub path: Option<String>,
}

/// Имя файла из пути (поддерживает и `\`, и `/`), либо сама строка.
pub fn file_name(path_or_name: &str) -> String {
    path_or_name
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .to_string()
}

/// Своих процессов и служебных программ Windows в списке не показываем.
pub fn curate(list: Vec<ProcessEntry>, windir: &str) -> Vec<ProcessEntry> {
    const OWN: [&str; 3] = ["aegis-vpn.exe", "aegis vpn.exe", "sing-box.exe"];
    let windir = windir.trim_end_matches(['\\', '/']).to_lowercase();
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<ProcessEntry> = Vec::new();
    for p in list {
        let Some(path) = p.path.as_deref() else { continue };
        let lower_path = path.to_lowercase();
        let lower_name = p.name.to_lowercase();
        if p.name.trim().is_empty()
            || OWN.contains(&lower_name.as_str())
            || (!windir.is_empty() && lower_path.starts_with(&windir))
            || seen.contains(&lower_name)
        {
            continue;
        }
        seen.push(lower_name);
        out.push(p);
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// PowerShell-скрипт: иконки exe в PNG (base64) одним JSON-объектом «путь → base64».
pub fn icons_script(paths: &[String]) -> String {
    let list = paths.iter().map(|p| ps_quote(p)).collect::<Vec<_>>().join(",");
    format!(
        "$ErrorActionPreference = 'SilentlyContinue'\n\
Add-Type -AssemblyName System.Drawing\n\
$r = [ordered]@{{}}\n\
foreach ($p in @({list})) {{\n\
  try {{\n\
    $i = [System.Drawing.Icon]::ExtractAssociatedIcon($p)\n\
    if ($i) {{\n\
      $b = $i.ToBitmap(); $ms = New-Object System.IO.MemoryStream\n\
      $b.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)\n\
      $r[$p] = [Convert]::ToBase64String($ms.ToArray())\n\
      $ms.Dispose(); $b.Dispose(); $i.Dispose()\n\
    }}\n\
  }} catch {{}}\n\
}}\n\
$r | ConvertTo-Json -Compress"
    )
}

/// Разбирает вывод `icons_script` в «путь → data URL».
pub fn parse_icons_output(out: &str) -> HashMap<String, String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(out.trim()) else {
        return HashMap::new();
    };
    v.as_object()
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|b| (k.clone(), format!("data:image/png;base64,{b}"))))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(name: &str, path: Option<&str>) -> ProcessEntry {
        ProcessEntry { name: name.into(), path: path.map(String::from) }
    }

    #[test]
    fn file_name_from_paths() {
        assert_eq!(file_name(r"C:\Games\cs2\cs2.exe"), "cs2.exe");
        assert_eq!(file_name("/usr/bin/firefox"), "firefox");
        assert_eq!(file_name(" chrome.exe "), "chrome.exe");
    }

    #[test]
    fn curate_filters_sorts_and_dedupes() {
        let list = vec![
            e("svchost.exe", Some(r"C:\Windows\System32\svchost.exe")),
            e("Discord.exe", Some(r"C:\Users\a\AppData\Local\Discord\Discord.exe")),
            e("discord.exe", Some(r"C:\Users\a\AppData\Local\Discord\app\discord.exe")),
            e("chrome.exe", Some(r"C:\Program Files\Google\Chrome\chrome.exe")),
            e("sing-box.exe", Some(r"C:\Aegis\sing-box.exe")),
            e("System", None),
        ];
        let out = curate(list, r"C:\Windows");
        let names: Vec<_> = out.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["chrome.exe", "Discord.exe"]);
    }

    #[test]
    fn icons_script_quotes_every_path() {
        let s = icons_script(&[r"C:\O'Neil\a.exe".into(), r"C:\b.exe".into()]);
        assert!(s.contains(r"@('C:\O''Neil\a.exe','C:\b.exe')"));
        assert!(s.contains("ExtractAssociatedIcon"));
        assert!(s.ends_with("ConvertTo-Json -Compress"));
    }

    #[test]
    fn icons_output_parsing() {
        let m = parse_icons_output(r#"{"C:\\a.exe":"QUJD"}"#);
        assert_eq!(m["C:\\a.exe"], "data:image/png;base64,QUJD");
        assert!(parse_icons_output("garbage").is_empty());
        assert!(parse_icons_output("{}").is_empty());
    }
}
