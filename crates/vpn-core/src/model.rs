use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::killswitch::ProfilePolicy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Vless,
    Vmess,
    Trojan,
    Shadowsocks,
    Hysteria2,
}

impl Protocol {
    pub fn label(self) -> &'static str {
        match self {
            Protocol::Vless => "VLESS",
            Protocol::Vmess => "VMess",
            Protocol::Trojan => "Trojan",
            Protocol::Shadowsocks => "Shadowsocks",
            Protocol::Hysteria2 => "Hysteria2",
        }
    }
}

/// Один прокси-сервер. `outbound` — готовый sing-box outbound (без tag).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub protocol: Protocol,
    pub host: String,
    pub port: u16,
    /// Краткое описание транспорта/безопасности, например "reality · tcp".
    pub transport: String,
    pub sub_id: Option<String>,
    pub link: String,
    pub outbound: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Subscription {
    pub id: String,
    pub name: String,
    pub url: String,
    pub updated_at: Option<u64>,
    pub used: Option<u64>,
    pub total: Option<u64>,
    pub expire: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TunStack {
    Mixed,
    System,
    Gvisor,
}

impl TunStack {
    pub fn as_str(self) -> &'static str {
        match self {
            TunStack::Mixed => "mixed",
            TunStack::System => "system",
            TunStack::Gvisor => "gvisor",
        }
    }
}

/// Режим раздельного туннелирования по процессам.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SplitMode {
    /// Всё через VPN (правила не применяются).
    Off,
    /// Весь трафик через VPN, кроме выбранных процессов.
    Bypass,
    /// Через VPN только выбранные процессы, остальное напрямую.
    Only,
}

/// Приложение в правилах раздельного туннелирования.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitApp {
    /// Имя процесса, например `cs2.exe`.
    pub name: String,
    /// Полный путь к exe, если известен.
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub kill_switch: bool,
    /// Пропускать локальную сеть (принтеры, NAS, роутер) мимо туннеля.
    pub lan_bypass: bool,
    pub ipv6: bool,
    pub tun_stack: TunStack,
    pub remote_dns: String,
    pub direct_dns: String,
    pub auto_connect: bool,
    pub start_minimized: bool,
    /// Домены/суффиксы, которые идут напрямую.
    pub bypass_domains: Vec<String>,
    pub split_mode: SplitMode,
    pub split_apps: Vec<SplitApp>,
    /// Идентификатор темы оформления (emerald, glass, starlight, crimson).
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            kill_switch: true,
            lan_bypass: true,
            ipv6: false,
            tun_stack: TunStack::Mixed,
            remote_dns: "1.1.1.1".into(),
            direct_dns: "1.1.1.1".into(),
            auto_connect: false,
            start_minimized: false,
            bypass_domains: Vec::new(),
            split_mode: SplitMode::Off,
            split_apps: Vec::new(),
            theme: "emerald".into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub servers: Vec<Server>,
    pub subscriptions: Vec<Subscription>,
    pub selected: Option<String>,
    pub settings: Settings,
    /// Флаг: kill switch сейчас включён в брандмауэре (для аварийного восстановления).
    pub killswitch_engaged: bool,
    /// Политика исходящих правил брандмауэра до включения kill switch.
    pub killswitch_backup: Vec<ProfilePolicy>,
}
