//! Kill switch для Windows: PowerShell-скрипты, которые через Windows Firewall
//! блокируют любой исходящий трафик, кроме ядра sing-box и самого туннеля.
//!
//! Идея: при политике «блокировать исходящие» разрешены только
//!  * процесс sing-box (он ходит к VPN-серверу по физическому интерфейсу),
//!  * пакеты с локальным адресом TUN-адаптера (трафик приложений, пущенный в туннель),
//!  * loopback, DHCP, ICMPv6 и (опционально) локальная сеть.
//!
//! Если ядро упало, TUN-адаптер исчезает, и весь остальной интернет остаётся заблокированным.

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde::{Deserialize, Serialize};

use crate::singbox::{TUN_V4_NET, TUN_V6_NET};

pub const RULE_GROUP: &str = "AegisVPN";
const PROFILES: [&str; 3] = ["Domain", "Private", "Public"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilePolicy {
    pub name: String,
    pub outbound_action: String,
}

#[derive(Debug, Clone)]
pub struct KillSwitchParams {
    pub core_path: String,
    pub lan_bypass: bool,
    pub ipv6: bool,
}

/// Экранирование строки для одинарных кавычек PowerShell.
pub fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Кодирует скрипт для `powershell -EncodedCommand` (UTF-16LE + base64).
pub fn encode_powershell(script: &str) -> String {
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    STANDARD.encode(bytes)
}

fn profiles_arg() -> String {
    PROFILES.join(",")
}

fn rule(name: &str, extra: &str) -> String {
    format!(
        "New-NetFirewallRule -DisplayName {} -Group $group -Direction Outbound -Action Allow -Profile Any {extra} | Out-Null\n",
        ps_quote(&format!("Aegis KS: {name}"))
    )
}

/// Скрипт запроса текущей политики. Вывод: строки `Имя=Действие`.
pub fn query_policy_script() -> String {
    "Get-NetFirewallProfile -All | ForEach-Object { \"$($_.Name)=$($_.DefaultOutboundAction)\" }".to_string()
}

pub fn parse_policy_output(out: &str) -> Vec<ProfilePolicy> {
    out.lines()
        .filter_map(|l| {
            let (name, action) = l.trim().split_once('=')?;
            let name = name.trim();
            let action = action.trim();
            let known_name = PROFILES.contains(&name);
            let known_action = matches!(action, "Allow" | "Block" | "NotConfigured");
            (known_name && known_action).then(|| ProfilePolicy {
                name: name.to_string(),
                outbound_action: action.to_string(),
            })
        })
        .collect()
}

pub fn engage_script(p: &KillSwitchParams) -> String {
    let mut s = String::new();
    s.push_str("$ErrorActionPreference = 'Stop'\n");
    s.push_str(&format!("$group = {}\n", ps_quote(RULE_GROUP)));
    // Старые правила запоминаем и удаляем в самом конце: сначала создаём новые разрешения,
    // потом включаем блокировку, и только затем убираем прежние. Так не бывает момента
    // «заблокировано, но разрешений нет», в том числе при повторном включении.
    s.push_str("$old = @(Get-NetFirewallRule -Group $group -ErrorAction SilentlyContinue)\n");
    s.push_str(&rule("core", &format!("-Program {}", ps_quote(&p.core_path))));
    s.push_str(&rule("tunnel v4", &format!("-LocalAddress {}", ps_quote(TUN_V4_NET))));
    if p.ipv6 {
        s.push_str(&rule("tunnel v6", &format!("-LocalAddress {}", ps_quote(TUN_V6_NET))));
    }
    s.push_str(&rule("loopback v4", "-RemoteAddress '127.0.0.0/8'"));
    s.push_str(&rule("loopback v6", "-RemoteAddress '::1'"));
    s.push_str(&rule("dhcp v4", "-Protocol UDP -LocalPort 68 -RemotePort 67"));
    s.push_str(&rule("dhcp v6", "-Protocol UDP -LocalPort 546 -RemotePort 547"));
    s.push_str(&rule("icmpv6", "-Protocol ICMPv6"));
    if p.lan_bypass {
        s.push_str(&rule(
            "lan",
            "-RemoteAddress '10.0.0.0/8','172.16.0.0/12','192.168.0.0/16','169.254.0.0/16','224.0.0.0/4','255.255.255.255','fe80::/10','ff00::/8'",
        ));
    }
    s.push_str(&format!(
        "Set-NetFirewallProfile -Profile {} -Enabled True -DefaultOutboundAction Block\n",
        profiles_arg()
    ));
    s.push_str("if ($old.Count -gt 0) { $old | Remove-NetFirewallRule }\n");
    s
}

/// Возвращает политику в исходное состояние и удаляет наши правила.
/// Block никогда не восстанавливается: прежнее состояние Block означало бы вечную блокировку
/// (так бывает, если бэкап снят уже при заблокированной сети). Без бэкапа ставится Allow.
/// Правила удаляются только после успешного сброса политики, а при любой ошибке скрипт завершается с кодом 1.
pub fn restore_script(prev: &[ProfilePolicy]) -> String {
    let mut s = String::new();
    s.push_str("$ErrorActionPreference = 'Stop'\n");
    s.push_str(&format!("$group = {}\n", ps_quote(RULE_GROUP)));
    s.push_str("try {\n");
    let mut covered: Vec<&str> = Vec::new();
    for p in prev {
        if !PROFILES.contains(&p.name.as_str()) || covered.contains(&p.name.as_str()) {
            continue;
        }
        let action = match p.outbound_action.as_str() {
            "NotConfigured" => "NotConfigured",
            _ => "Allow",
        };
        covered.push(p.name.as_str());
        s.push_str(&format!("  Set-NetFirewallProfile -Profile {} -DefaultOutboundAction {action}\n", p.name));
    }
    // Профили без бэкапа тоже возвращаем в безопасное значение.
    let rest: Vec<&str> = PROFILES.iter().copied().filter(|n| !covered.contains(n)).collect();
    if !rest.is_empty() {
        s.push_str(&format!("  Set-NetFirewallProfile -Profile {} -DefaultOutboundAction Allow\n", rest.join(",")));
    }
    s.push_str("  Get-NetFirewallRule -Group $group -ErrorAction SilentlyContinue | Remove-NetFirewallRule\n");
    s.push_str("} catch {\n  [Console]::Error.WriteLine($_.Exception.Message)\n  exit 1\n}\n");
    s
}

/// Состояние для проверки при старте: профили и число правил Aegis.
/// Вывод: строки `Имя=Действие` и строка `RULES=<число>`.
pub fn query_state_script() -> String {
    format!(
        "Get-NetFirewallProfile -All | ForEach-Object {{ \"$($_.Name)=$($_.DefaultOutboundAction)\" }}\n\"RULES=$(@(Get-NetFirewallRule -Group {} -ErrorAction SilentlyContinue).Count)\"",
        ps_quote(RULE_GROUP)
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirewallState {
    pub profiles: Vec<ProfilePolicy>,
    pub our_rules: usize,
}

impl FirewallState {
    /// Остались ли следы kill switch (наши правила или блокировка при них).
    pub fn is_stale(&self) -> bool {
        self.our_rules > 0
    }
}

pub fn parse_state_output(out: &str) -> FirewallState {
    let our_rules = out
        .lines()
        .find_map(|l| l.trim().strip_prefix("RULES=").and_then(|n| n.trim().parse().ok()))
        .unwrap_or(0);
    FirewallState { profiles: parse_policy_output(out), our_rules }
}

/// Скрипт, останавливающий «осиротевший» sing-box из нашей папки (после аварийного закрытия приложения).
pub fn kill_stale_core_script(core_path: &str) -> String {
    format!(
        "Get-Process -Name 'sing-box' -ErrorAction SilentlyContinue | Where-Object {{ $_.Path -eq {} }} | Stop-Process -Force -ErrorAction SilentlyContinue",
        ps_quote(core_path)
    )
}

/// Убирает префикс `\\?\` у обычных путей Windows: Windows Firewall его не понимает.
pub fn clean_windows_path(p: &str) -> String {
    match p.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => rest.to_string(),
        _ => p.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(lan: bool, v6: bool) -> KillSwitchParams {
        KillSwitchParams { core_path: r"C:\Program Files\Aegis\sing-box.exe".into(), lan_bypass: lan, ipv6: v6 }
    }

    #[test]
    fn quoting_handles_apostrophes() {
        assert_eq!(ps_quote("it's"), "'it''s'");
        let s = engage_script(&KillSwitchParams { core_path: r"C:\O'Neil\sing-box.exe".into(), lan_bypass: false, ipv6: false });
        assert!(s.contains(r"-Program 'C:\O''Neil\sing-box.exe'"));
    }

    #[test]
    fn engage_blocks_only_after_allow_rules() {
        let s = engage_script(&params(true, true));
        let block = s.find("-DefaultOutboundAction Block").unwrap();
        for needle in ["Aegis KS: core", "tunnel v4", "tunnel v6", "loopback v4", "dhcp v4", "icmpv6", "Aegis KS: lan"] {
            assert!(s.find(needle).unwrap() < block, "{needle} должен идти до блокировки");
        }
        assert!(s.contains("-LocalAddress '172.19.0.0/30'"));
        assert!(s.contains("-Profile Domain,Private,Public"));
    }

    #[test]
    fn optional_rules() {
        let s = engage_script(&params(false, false));
        assert!(!s.contains("tunnel v6"));
        assert!(!s.contains("Aegis KS: lan"));
    }

    #[test]
    fn policy_roundtrip() {
        let out = "Domain=Allow\r\nPrivate=Allow\r\nPublic=Block\r\nBogus=Allow\r\nPublic=Evil; calc\r\n";
        let pols = parse_policy_output(out);
        assert_eq!(pols.len(), 3);
        let r = restore_script(&pols);
        // Block из бэкапа никогда не возвращается — иначе вечная блокировка.
        assert!(r.contains("-Profile Public -DefaultOutboundAction Allow"));
        assert!(!r.contains("DefaultOutboundAction Block"));
        assert!(r.contains("Remove-NetFirewallRule"));
        assert!(!r.contains("Bogus"));
    }

    #[test]
    fn restore_without_backup_allows_everything() {
        let r = restore_script(&[]);
        assert!(r.contains("-Profile Domain,Private,Public -DefaultOutboundAction Allow"));
        // Правила удаляются только после сброса политики, а ошибка даёт exit 1.
        assert!(r.find("Set-NetFirewallProfile").unwrap() < r.find("Remove-NetFirewallRule").unwrap());
        assert!(r.contains("exit 1"));
    }

    #[test]
    fn engage_keeps_old_rules_until_new_ones_are_active() {
        let s = engage_script(&params(true, false));
        assert!(s.contains("-Enabled True -DefaultOutboundAction Block"));
        let block = s.find("-DefaultOutboundAction Block").unwrap();
        let remove_old = s.find("$old | Remove-NetFirewallRule").unwrap();
        assert!(remove_old > block);
        assert_eq!(s.matches("Remove-NetFirewallRule").count(), 1);
    }

    #[test]
    fn stale_state_detection() {
        let st = parse_state_output("Domain=Allow\nPrivate=Block\nPublic=Block\nRULES=9\n");
        assert!(st.is_stale());
        assert_eq!(st.profiles.len(), 3);
        assert!(!parse_state_output("Domain=Allow\nPrivate=Allow\nPublic=Allow\nRULES=0\n").is_stale());
        // Чужая блокировка без наших правил не наша забота.
        assert!(!parse_state_output("Domain=Block\nRULES=0").is_stale());
    }

    #[test]
    fn verbatim_paths_are_cleaned() {
        assert_eq!(clean_windows_path(r"\\?\C:\App\sing-box.exe"), r"C:\App\sing-box.exe");
        assert_eq!(clean_windows_path(r"\\?\UNC\srv\share"), r"\\?\UNC\srv\share");
        assert_eq!(clean_windows_path(r"C:\x"), r"C:\x");
    }

    #[test]
    fn stale_core_script_quotes_path() {
        let s = kill_stale_core_script(r"C:\O'Neil\sing-box.exe");
        assert!(s.contains(r"'C:\O''Neil\sing-box.exe'"));
    }

    #[test]
    fn encoding_is_utf16le_base64() {
        assert_eq!(encode_powershell("a"), "YQA=");
    }
}
