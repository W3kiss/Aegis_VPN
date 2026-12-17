//! Tauri-команды, вызываемые из интерфейса.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, State};
use vpn_core::apps::{self, ProcessEntry};
use vpn_core::link::{parse_link, stable_id};
use vpn_core::model::{Settings, SplitApp, Subscription};
use vpn_core::subscription::{parse_profile_title, parse_subscription_body, parse_userinfo, SubscriptionMeta};

use crate::vpn::{Snapshot, Traffic, Vpn};

type Shared<'a> = State<'a, Arc<Vpn>>;

const MAX_SUB_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub added: usize,
    pub skipped: Vec<String>,
    pub subscription: Option<String>,
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_snapshot(vpn: Shared<'_>) -> Snapshot {
    vpn.snapshot()
}

#[tauri::command]
pub fn get_logs(vpn: Shared<'_>) -> Vec<String> {
    vpn.logs()
}

#[tauri::command]
pub async fn connect(app: AppHandle, vpn: Shared<'_>) -> Result<(), String> {
    let vpn = vpn.inner().clone();
    blocking(move || vpn.connect(&app)).await?
}

#[tauri::command]
pub async fn disconnect(app: AppHandle, vpn: Shared<'_>) -> Result<(), String> {
    let vpn = vpn.inner().clone();
    blocking(move || vpn.disconnect(&app)).await?
}

/// Аварийное восстановление интернета: снимает kill switch в любом состоянии.
#[tauri::command]
pub async fn recover_internet(app: AppHandle, vpn: Shared<'_>) -> Result<(), String> {
    let vpn = vpn.inner().clone();
    blocking(move || {
        let r = vpn.disengage(true);
        vpn.emit(&app);
        r
    })
    .await?
}

#[tauri::command]
pub async fn select_server(app: AppHandle, vpn: Shared<'_>, id: String) -> Result<(), String> {
    let vpn = vpn.inner().clone();
    blocking(move || {
        vpn.mutate(&app, |s| s.select(&id)).map_err(|e| e.to_string())?;
        let active = matches!(vpn.snapshot().phase, crate::vpn::Phase::Connected | crate::vpn::Phase::Connecting);
        if active {
            vpn.switch_server(&app)?;
        }
        Ok(())
    })
    .await?
}

#[tauri::command]
pub fn remove_server(app: AppHandle, vpn: Shared<'_>, id: String) {
    vpn.mutate(&app, |s| s.remove_server(&id));
}

#[tauri::command]
pub fn remove_subscription(app: AppHandle, vpn: Shared<'_>, id: String) {
    vpn.mutate(&app, |s| s.remove_subscription(&id));
}

#[tauri::command]
pub async fn update_settings(app: AppHandle, vpn: Shared<'_>, settings: Settings) -> Result<(), String> {
    let vpn = vpn.inner().clone();
    blocking(move || {
        let (ks_changed, split_changed) = vpn.read(|s| {
            (
                s.settings.kill_switch != settings.kill_switch,
                s.settings.split_mode != settings.split_mode || s.settings.split_apps != settings.split_apps,
            )
        });
        vpn.mutate(&app, |s| s.settings = settings);
        if ks_changed {
            vpn.apply_killswitch_setting(&app)?;
        }
        // Правила маршрутизации зашиты в конфиг ядра, поэтому при их смене переподключаемся
        // (kill switch при этом не снимается).
        if split_changed && matches!(vpn.snapshot().phase, crate::vpn::Phase::Connected | crate::vpn::Phase::Connecting) {
            vpn.switch_server(&app)?;
        }
        Ok(())
    })
    .await?
}

// ---------- приложения для раздельного туннелирования ----------

/// Запущенные сейчас программы (без системных процессов Windows и самого Aegis).
#[tauri::command]
pub async fn list_processes() -> Result<Vec<ProcessEntry>, String> {
    blocking(|| {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
        let mut sys = System::new().map_err(|e| e.to_string())?;
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
        );
        let list = sys
            .processes()
            .values()
            .map(|p| ProcessEntry {
                name: p.name().to_string_lossy().into_owned(),
                path: p.exe().map(|e| e.to_string_lossy().into_owned()),
            })
            .collect();
        let windir = std::env::var("SystemRoot").unwrap_or_default();
        Ok(apps::curate(list, &windir))
    })
    .await?
}

/// Иконки приложений («путь → data URL»). Только Windows; в остальных случаях пусто.
#[tauri::command]
pub async fn get_app_icons(paths: Vec<String>) -> Result<HashMap<String, String>, String> {
    blocking(move || {
        let paths: Vec<String> = paths.into_iter().take(80).collect();
        if paths.is_empty() {
            return HashMap::new();
        }
        crate::sys::run_powershell(&apps::icons_script(&paths))
            .map(|out| apps::parse_icons_output(&out))
            .unwrap_or_default()
    })
    .await
}

/// Системный диалог выбора .exe. Возвращает приложение или None, если пользователь отменил.
#[tauri::command]
pub async fn pick_exe(app: AppHandle) -> Result<Option<SplitApp>, String> {
    use tauri_plugin_dialog::DialogExt;
    blocking(move || {
        let picked = app
            .dialog()
            .file()
            .set_title("Выбери программу (.exe)")
            .add_filter("Программы", &["exe"])
            .blocking_pick_file()?;
        let path = picked.into_path().ok()?;
        let path_str = path.to_string_lossy().into_owned();
        Some(SplitApp { name: apps::file_name(&path_str), path: Some(path_str) })
    })
    .await
}

// ---------- импорт ----------

fn is_url(s: &str) -> bool {
    !s.contains('\n') && (s.starts_with("http://") || s.starts_with("https://"))
}

async fn fetch_subscription(url: &str) -> Result<(String, SubscriptionMeta), String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("Aegis/0.1 (sing-box)")
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Не удалось загрузить подписку: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Сервер подписки ответил: {}", resp.status()));
    }
    let header = |name: &str| resp.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
    let mut meta = header("subscription-userinfo").map(|h| parse_userinfo(&h)).unwrap_or_default();
    meta.title = header("profile-title").and_then(|h| parse_profile_title(&h));
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() > MAX_SUB_BYTES {
        return Err("Подписка слишком большая".into());
    }
    Ok((String::from_utf8_lossy(&bytes).into_owned(), meta))
}

fn sub_name(meta: &SubscriptionMeta, url: &str) -> String {
    meta.title.clone().unwrap_or_else(|| {
        reqwest::Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_else(|| "Подписка".into())
    })
}

async fn import_subscription(app: &AppHandle, vpn: &Arc<Vpn>, url: &str) -> Result<ImportReport, String> {
    let (body, meta) = fetch_subscription(url).await?;
    let sub_id = stable_id(url);
    let parsed = parse_subscription_body(&body, &sub_id);
    if parsed.servers.is_empty() {
        let why = parsed.skipped.first().cloned().unwrap_or_else(|| "серверов не найдено".into());
        return Err(format!("В подписке нет поддерживаемых серверов ({why})"));
    }
    let count = parsed.servers.len();
    let name = sub_name(&meta, url);
    let url = url.to_string();
    vpn.mutate(app, |s| {
        let previous = s.subscriptions.iter().find(|x| x.id == sub_id).cloned();
        s.upsert_subscription(Subscription {
            id: sub_id.clone(),
            name: previous.map(|p| p.name).filter(|_| meta.title.is_none()).unwrap_or(name.clone()),
            url,
            updated_at: Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)),
            used: meta.download.zip(meta.upload).map(|(d, u)| d + u).or(meta.download),
            total: meta.total,
            expire: meta.expire,
        });
        s.replace_subscription_servers(&sub_id, parsed.servers);
    });
    Ok(ImportReport { added: count, skipped: parsed.skipped, subscription: Some(name) })
}

/// Импорт из буфера: ссылка на подписку, одна или несколько share-ссылок, либо base64-список.
#[tauri::command]
pub async fn import_text(app: AppHandle, vpn: Shared<'_>, text: String) -> Result<ImportReport, String> {
    let vpn = vpn.inner().clone();
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("Пусто. Вставь ссылку на подписку или vless://…".into());
    }
    if is_url(&text) {
        return import_subscription(&app, &vpn, &text).await;
    }
    let parsed = parse_subscription_body(&text, "");
    if parsed.servers.is_empty() {
        // Одиночная ссылка: покажем настоящую причину отказа.
        let reason = parse_link(text.lines().next().unwrap_or(""), None)
            .err()
            .map(|e| e.to_string())
            .or_else(|| parsed.skipped.first().cloned())
            .unwrap_or_else(|| "не похоже на ссылку прокси".into());
        return Err(format!("Не удалось импортировать: {reason}"));
    }
    let servers: Vec<_> = parsed
        .servers
        .into_iter()
        .map(|mut s| {
            s.sub_id = None;
            s
        })
        .collect();
    let added = vpn.mutate(&app, |s| s.add_servers(servers));
    Ok(ImportReport { added, skipped: parsed.skipped, subscription: None })
}

#[tauri::command]
pub async fn refresh_subscription(app: AppHandle, vpn: Shared<'_>, id: String) -> Result<ImportReport, String> {
    let vpn = vpn.inner().clone();
    let url = vpn
        .read(|s| s.subscriptions.iter().find(|x| x.id == id).map(|x| x.url.clone()))
        .ok_or("Подписка не найдена")?;
    import_subscription(&app, &vpn, &url).await
}

// ---------- статистика и пинг ----------

#[tauri::command]
pub async fn get_traffic(vpn: Shared<'_>) -> Result<Option<Traffic>, String> {
    let Some((port, secret, uptime)) = vpn.traffic_endpoint() else {
        return Ok(None);
    };
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = client
        .get(format!("http://127.0.0.1:{port}/connections"))
        .bearer_auth(secret)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    Ok(Some(Traffic {
        upload_total: v["uploadTotal"].as_u64().unwrap_or(0),
        download_total: v["downloadTotal"].as_u64().unwrap_or(0),
        uptime_secs: uptime.as_secs(),
    }))
}

/// Задержка через туннель (мс) по данным ядра: тест через outbound «proxy».
#[tauri::command]
pub async fn get_latency(vpn: Shared<'_>) -> Result<Option<u32>, String> {
    let Some((port, secret, _)) = vpn.traffic_endpoint() else {
        return Ok(None);
    };
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(format!("http://127.0.0.1:{port}/proxies/proxy/delay"))
        .query(&[("url", "http://www.gstatic.com/generate_204"), ("timeout", "5000")])
        .bearer_auth(secret)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    Ok(v["delay"].as_u64().map(|d| d as u32))
}

/// TCP-пинг до серверов (мс). Для Hysteria2 (UDP) и недоступных серверов — null.
#[tauri::command]
pub async fn ping_servers(vpn: Shared<'_>) -> Result<HashMap<String, Option<u32>>, String> {
    use tokio::net::TcpStream;
    use tokio::time::{timeout, Instant};

    let targets: Vec<_> = vpn.read(|s| {
        s.servers
            .iter()
            .map(|x| (x.id.clone(), x.host.clone(), x.port, x.protocol))
            .collect()
    });
    let mut tasks = Vec::new();
    for (id, host, port, protocol) in targets {
        tasks.push(tauri::async_runtime::spawn(async move {
            if protocol == vpn_core::model::Protocol::Hysteria2 {
                return (id, None);
            }
            let start = Instant::now();
            let ok = timeout(Duration::from_secs(3), TcpStream::connect((host.as_str(), port))).await;
            let ms = matches!(ok, Ok(Ok(_))).then(|| start.elapsed().as_millis() as u32);
            (id, ms)
        }));
    }
    let mut out = HashMap::new();
    for t in tasks {
        if let Ok((id, ms)) = t.await {
            out.insert(id, ms);
        }
    }
    Ok(out)
}
