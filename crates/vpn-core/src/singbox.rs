//! Генерация конфига sing-box (формат 1.12+) с TUN-режимом.

use serde_json::{json, Value};

use crate::model::{Server, Settings, SplitMode};

pub const TUN_V4: &str = "172.19.0.1/30";
pub const TUN_V4_NET: &str = "172.19.0.0/30";
pub const TUN_V6: &str = "fdfe:dcba:9876::1/126";
pub const TUN_V6_NET: &str = "fdfe:dcba:9876::/126";
pub const TUN_NAME: &str = "Aegis";
pub const PROXY_TAG: &str = "proxy";

#[derive(Debug, Clone)]
pub struct RuntimeOpts {
    pub clash_port: u16,
    pub clash_secret: String,
}

pub fn build_config(server: &Server, settings: &Settings, rt: &RuntimeOpts) -> Value {
    let mut proxy = server.outbound.clone();
    if let Some(obj) = proxy.as_object_mut() {
        obj.insert("tag".into(), json!(PROXY_TAG));
    }

    let mut tun_addr = vec![json!(TUN_V4)];
    if settings.ipv6 {
        tun_addr.push(json!(TUN_V6));
    }

    let mut dns_rules: Vec<Value> = Vec::new();
    let mut route_rules: Vec<Value> = vec![
        json!({ "action": "sniff" }),
        json!({ "protocol": "dns", "action": "hijack-dns" }),
    ];
    // Раздельное туннелирование по процессам. Поля одного правила объединяются по «И»,
    // поэтому имена и пути идут отдельными правилами. На Windows имя процесса сравнивается
    // с учётом регистра, поэтому добавляем и оригинал, и вариант в нижнем регистре.
    let (names, paths) = split_targets(settings);
    let mut route_final = PROXY_TAG;
    let mut dns_final = "dns-remote";
    if !(names.is_empty() && paths.is_empty()) && settings.split_mode != SplitMode::Off {
        let (outbound, dns_server) = match settings.split_mode {
            SplitMode::Bypass => ("direct", "dns-direct"),
            _ => (PROXY_TAG, "dns-remote"),
        };
        if settings.split_mode == SplitMode::Only {
            route_final = "direct";
            dns_final = "dns-direct";
        }
        if !names.is_empty() {
            route_rules.push(json!({ "process_name": names, "outbound": outbound }));
            dns_rules.push(json!({ "process_name": names, "server": dns_server }));
        }
        if !paths.is_empty() {
            route_rules.push(json!({ "process_path": paths, "outbound": outbound }));
            dns_rules.push(json!({ "process_path": paths, "server": dns_server }));
        }
    }

    let bypass: Vec<&String> = settings
        .bypass_domains
        .iter()
        .filter(|d| !d.trim().is_empty())
        .collect();
    if !bypass.is_empty() {
        dns_rules.push(json!({ "domain_suffix": bypass, "server": "dns-direct" }));
        route_rules.push(json!({ "domain_suffix": bypass, "outbound": "direct" }));
    }
    if settings.lan_bypass {
        route_rules.push(json!({ "ip_is_private": true, "outbound": "direct" }));
    }

    let mut dns = json!({
        "servers": [
            { "type": "https", "tag": "dns-remote", "server": settings.remote_dns, "detour": PROXY_TAG },
            { "type": "udp", "tag": "dns-direct", "server": settings.direct_dns }
        ],
        "rules": dns_rules,
        "final": dns_final
    });
    if !settings.ipv6 {
        dns["strategy"] = json!("ipv4_only");
    }

    json!({
        "log": { "level": "info", "disable_color": true, "timestamp": false },
        "dns": dns,
        "inbounds": [{
            "type": "tun",
            "tag": "tun-in",
            "interface_name": TUN_NAME,
            "address": tun_addr,
            "auto_route": true,
            "strict_route": true,
            "stack": settings.tun_stack.as_str()
        }],
        "outbounds": [
            proxy,
            { "type": "direct", "tag": "direct" }
        ],
        "route": {
            "auto_detect_interface": true,
            "default_domain_resolver": "dns-direct",
            "rules": route_rules,
            "final": route_final
        },
        "experimental": {
            "clash_api": {
                "external_controller": format!("127.0.0.1:{}", rt.clash_port),
                "secret": rt.clash_secret
            }
        }
    })
}

/// Имена и пути процессов для правил маршрутизации (без пустых и повторов).
fn split_targets(settings: &Settings) -> (Vec<String>, Vec<String>) {
    let mut names: Vec<String> = Vec::new();
    let mut paths: Vec<String> = Vec::new();
    let push_unique = |list: &mut Vec<String>, v: String| {
        if !v.is_empty() && !list.contains(&v) {
            list.push(v);
        }
    };
    for app in &settings.split_apps {
        let name = app.name.trim().to_string();
        push_unique(&mut names, name.to_lowercase());
        push_unique(&mut names, name);
        if let Some(p) = app.path.as_deref().map(str::trim) {
            push_unique(&mut paths, p.to_string());
        }
    }
    (names, paths)
}

/// Случайный секрет для локального API ядра.
pub fn random_secret() -> String {
    let mut buf = [0u8; 16];
    getrandom::fill(&mut buf).expect("системный ГСЧ недоступен");
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::parse_link;

    fn server() -> Server {
        parse_link(
            "vless://b831381d-6324-4d53-ad4f-8cda48b30811@1.2.3.4:443?security=reality&pbk=K&sid=1&sni=x.com#A",
            None,
        )
        .unwrap()
    }

    fn rt() -> RuntimeOpts {
        RuntimeOpts { clash_port: 19090, clash_secret: "s3cret".into() }
    }

    #[test]
    fn default_config_shape() {
        let c = build_config(&server(), &Settings::default(), &rt());
        assert_eq!(c["inbounds"][0]["type"], "tun");
        assert_eq!(c["inbounds"][0]["strict_route"], true);
        assert_eq!(c["inbounds"][0]["address"], json!([TUN_V4]));
        assert_eq!(c["outbounds"][0]["tag"], "proxy");
        assert_eq!(c["outbounds"][0]["type"], "vless");
        assert_eq!(c["route"]["final"], "proxy");
        assert_eq!(c["dns"]["strategy"], "ipv4_only");
        assert_eq!(c["experimental"]["clash_api"]["external_controller"], "127.0.0.1:19090");
        // lan_bypass по умолчанию включён
        assert!(c["route"]["rules"].as_array().unwrap().iter().any(|r| r["ip_is_private"] == true));
    }

    #[test]
    fn ipv6_bypass_and_no_lan() {
        let s = Settings {
            ipv6: true,
            lan_bypass: false,
            bypass_domains: vec!["example.ru".into(), "  ".into()],
            ..Settings::default()
        };
        let c = build_config(&server(), &s, &rt());
        assert_eq!(c["inbounds"][0]["address"].as_array().unwrap().len(), 2);
        assert!(c["dns"].get("strategy").is_none());
        let rules = c["route"]["rules"].as_array().unwrap();
        assert!(!rules.iter().any(|r| r["ip_is_private"] == true));
        assert!(rules.iter().any(|r| r["domain_suffix"] == json!(["example.ru"])));
        assert_eq!(c["dns"]["rules"][0]["server"], "dns-direct");
    }

    fn split_settings(mode: SplitMode) -> Settings {
        Settings {
            split_mode: mode,
            split_apps: vec![
                crate::model::SplitApp { name: "CS2.exe".into(), path: Some(r"C:\Games\cs2\cs2.exe".into()) },
                crate::model::SplitApp { name: "discord.exe".into(), path: None },
                crate::model::SplitApp { name: "  ".into(), path: None },
            ],
            ..Settings::default()
        }
    }

    #[test]
    fn split_bypass_routes_selected_processes_direct() {
        let c = build_config(&server(), &split_settings(SplitMode::Bypass), &rt());
        let rules = c["route"]["rules"].as_array().unwrap();
        let by_name = rules.iter().find(|r| r.get("process_name").is_some()).unwrap();
        assert_eq!(by_name["outbound"], "direct");
        assert_eq!(by_name["process_name"], json!(["cs2.exe", "CS2.exe", "discord.exe"]));
        let by_path = rules.iter().find(|r| r.get("process_path").is_some()).unwrap();
        assert_eq!(by_path["process_path"], json!([r"C:\Games\cs2\cs2.exe"]));
        // sniff и hijack-dns остаются первыми, иначе DNS перестанет перехватываться
        assert_eq!(rules[0]["action"], "sniff");
        assert_eq!(rules[1]["action"], "hijack-dns");
        assert_eq!(c["route"]["final"], "proxy");
        assert_eq!(c["dns"]["final"], "dns-remote");
        assert_eq!(c["dns"]["rules"][0]["server"], "dns-direct");
    }

    #[test]
    fn split_only_sends_selected_to_proxy_and_rest_direct() {
        let c = build_config(&server(), &split_settings(SplitMode::Only), &rt());
        let rules = c["route"]["rules"].as_array().unwrap();
        let by_name = rules.iter().find(|r| r.get("process_name").is_some()).unwrap();
        assert_eq!(by_name["outbound"], "proxy");
        assert_eq!(c["route"]["final"], "direct");
        assert_eq!(c["dns"]["final"], "dns-direct");
        assert_eq!(c["dns"]["rules"][0]["server"], "dns-remote");
    }

    #[test]
    fn split_off_or_empty_changes_nothing() {
        let off = build_config(&server(), &split_settings(SplitMode::Off), &rt());
        assert!(!off.to_string().contains("process_name"));
        let empty = Settings { split_mode: SplitMode::Only, ..Settings::default() };
        let c = build_config(&server(), &empty, &rt());
        // «Только выбранные» без выбранных приложений не должно отправлять всё напрямую
        assert_eq!(c["route"]["final"], "proxy");
    }

    #[test]
    fn secret_is_random_hex() {
        let a = random_secret();
        assert_eq!(a.len(), 32);
        assert_ne!(a, random_secret());
    }
}
