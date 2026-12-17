//! Разбор share-ссылок (vless://, vmess://, trojan://, ss://, hysteria2://)
//! в готовые sing-box outbound'ы.

use std::collections::HashMap;

use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use percent_encoding::percent_decode_str;
use serde_json::{json, Map, Value};
use url::Url;

use crate::error::{Error, Result};
use crate::model::{Protocol, Server};

/// Стабильный короткий id по содержимому ссылки (FNV-1a 64).
pub fn stable_id(input: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in input.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

/// Декодирует base64 в любом из распространённых вариантов (url-safe/обычный, с паддингом и без).
pub fn b64_decode(input: &str) -> Option<Vec<u8>> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let trimmed = cleaned.trim_end_matches('=');
    URL_SAFE_NO_PAD
        .decode(trimmed)
        .or_else(|_| STANDARD_NO_PAD.decode(trimmed))
        .or_else(|_| URL_SAFE.decode(&cleaned))
        .or_else(|_| STANDARD.decode(&cleaned))
        .ok()
}

fn pct_decode(s: &str) -> String {
    percent_decode_str(s).decode_utf8_lossy().into_owned()
}

type Params = HashMap<String, String>;

fn param<'a>(p: &'a Params, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| p.get(*k).map(String::as_str))
        .filter(|v| !v.is_empty())
}

fn truthy(v: Option<&str>) -> bool {
    matches!(v, Some("1") | Some("true") | Some("True") | Some("TRUE"))
}

/// Разбирает ссылку любого поддерживаемого протокола.
pub fn parse_link(link: &str, sub_id: Option<String>) -> Result<Server> {
    let link = link.trim();
    let (scheme, _) = link
        .split_once("://")
        .ok_or_else(|| Error::InvalidLink("нет «://»".into()))?;
    let mut server = match scheme.to_ascii_lowercase().as_str() {
        "vless" => parse_vless(link)?,
        "vmess" => parse_vmess(link)?,
        "trojan" => parse_trojan(link)?,
        "ss" => parse_shadowsocks(link)?,
        "hysteria2" | "hy2" => parse_hysteria2(link)?,
        other => return Err(Error::UnsupportedScheme(other.to_string())),
    };
    server.id = stable_id(link);
    server.link = link.to_string();
    server.sub_id = sub_id;
    Ok(server)
}

struct Parsed {
    url: Url,
    params: Params,
    name: Option<String>,
}

fn parse_url(link: &str) -> Result<Parsed> {
    let url = Url::parse(link).map_err(|e| Error::InvalidLink(e.to_string()))?;
    let params = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let name = url
        .fragment()
        .map(pct_decode)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok(Parsed { url, params, name })
}

fn host_of(url: &Url) -> Result<String> {
    let host = url.host_str().ok_or(Error::MissingField("host"))?;
    Ok(host.trim_start_matches('[').trim_end_matches(']').to_string())
}

fn blank_server(protocol: Protocol, name: Option<String>, host: &str, port: u16) -> Server {
    Server {
        id: String::new(),
        name: name.unwrap_or_else(|| format!("{host}:{port}")),
        protocol,
        host: host.to_string(),
        port,
        transport: String::new(),
        sub_id: None,
        link: String::new(),
        outbound: Value::Null,
    }
}

/// Транспорт sing-box из параметров ссылки. Возвращает (transport, описание).
fn transport_from(params: &Params) -> Result<(Option<Value>, String)> {
    let kind = param(params, &["type", "net"]).unwrap_or("tcp");
    let path = param(params, &["path"]).map(pct_decode);
    let host = param(params, &["host"]).map(pct_decode);
    match kind {
        "tcp" | "raw" => Ok((None, "tcp".into())),
        "ws" => {
            let mut t = Map::new();
            t.insert("type".into(), json!("ws"));
            t.insert("path".into(), json!(path.unwrap_or_else(|| "/".into())));
            if let Some(h) = host {
                t.insert("headers".into(), json!({ "Host": h }));
            }
            Ok((Some(Value::Object(t)), "ws".into()))
        }
        "grpc" => {
            let service = param(params, &["serviceName", "path"])
                .map(pct_decode)
                .unwrap_or_default();
            Ok((
                Some(json!({ "type": "grpc", "service_name": service })),
                "grpc".into(),
            ))
        }
        "httpupgrade" => {
            let mut t = Map::new();
            t.insert("type".into(), json!("httpupgrade"));
            t.insert("path".into(), json!(path.unwrap_or_else(|| "/".into())));
            if let Some(h) = host {
                t.insert("host".into(), json!(h));
            }
            Ok((Some(Value::Object(t)), "httpupgrade".into()))
        }
        "h2" | "http" => {
            let mut t = Map::new();
            t.insert("type".into(), json!("http"));
            t.insert("path".into(), json!(path.unwrap_or_else(|| "/".into())));
            if let Some(h) = host {
                t.insert("host".into(), json!([h]));
            }
            Ok((Some(Value::Object(t)), "h2".into()))
        }
        other => Err(Error::Unsupported(format!(
            "транспорт «{other}» не поддерживается ядром sing-box"
        ))),
    }
}

/// TLS/Reality блок. `default_tls` — включать ли TLS, если security не указан (trojan).
fn tls_from(params: &Params, fallback_sni: &str, default_tls: bool) -> Result<(Option<Value>, &'static str)> {
    let security = param(params, &["security"]).unwrap_or(if default_tls { "tls" } else { "none" });
    match security {
        "none" => Ok((None, "")),
        "tls" | "reality" => {
            let sni = param(params, &["sni", "peer", "serverName"])
                .map(pct_decode)
                .or_else(|| param(params, &["host"]).map(pct_decode))
                .unwrap_or_else(|| fallback_sni.to_string());
            let mut tls = Map::new();
            tls.insert("enabled".into(), json!(true));
            tls.insert("server_name".into(), json!(sni));
            if truthy(param(params, &["allowInsecure", "insecure"])) {
                tls.insert("insecure".into(), json!(true));
            }
            if let Some(alpn) = param(params, &["alpn"]) {
                let list: Vec<String> = pct_decode(alpn)
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if !list.is_empty() {
                    tls.insert("alpn".into(), json!(list));
                }
            }
            let fp = param(params, &["fp"]);
            if security == "reality" {
                let pbk = param(params, &["pbk"]).ok_or(Error::MissingField("pbk (Reality public key)"))?;
                let sid = param(params, &["sid"]).unwrap_or("");
                tls.insert(
                    "utls".into(),
                    json!({ "enabled": true, "fingerprint": fp.unwrap_or("chrome") }),
                );
                tls.insert(
                    "reality".into(),
                    json!({ "enabled": true, "public_key": pbk, "short_id": sid }),
                );
                Ok((Some(Value::Object(tls)), "reality"))
            } else {
                if let Some(fp) = fp.filter(|f| *f != "none") {
                    tls.insert("utls".into(), json!({ "enabled": true, "fingerprint": fp }));
                }
                Ok((Some(Value::Object(tls)), "tls"))
            }
        }
        other => Err(Error::Unsupported(format!("security=«{other}»"))),
    }
}

fn describe(security: &str, transport: &str) -> String {
    if security.is_empty() {
        transport.to_string()
    } else {
        format!("{security} · {transport}")
    }
}

fn base_outbound(kind: &str, host: &str, port: u16) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("type".into(), json!(kind));
    o.insert("server".into(), json!(host));
    o.insert("server_port".into(), json!(port));
    o
}

fn parse_vless(link: &str) -> Result<Server> {
    let Parsed { url, params, name } = parse_url(link)?;
    let host = host_of(&url)?;
    let port = url.port().ok_or(Error::MissingField("port"))?;
    let uuid = pct_decode(url.username());
    if uuid.is_empty() {
        return Err(Error::MissingField("uuid"));
    }
    if let Some(enc) = param(&params, &["encryption"]) {
        if enc != "none" {
            return Err(Error::Unsupported(format!("vless encryption=«{enc}»")));
        }
    }
    let (transport, tdesc) = transport_from(&params)?;
    let (tls, sdesc) = tls_from(&params, &host, false)?;

    let mut o = base_outbound("vless", &host, port);
    o.insert("uuid".into(), json!(uuid));
    if let Some(flow) = param(&params, &["flow"]) {
        o.insert("flow".into(), json!(flow));
    }
    o.insert("packet_encoding".into(), json!("xudp"));
    if let Some(tls) = tls {
        o.insert("tls".into(), tls);
    }
    if let Some(t) = transport {
        o.insert("transport".into(), t);
    }

    let mut s = blank_server(Protocol::Vless, name, &host, port);
    s.transport = describe(sdesc, &tdesc);
    s.outbound = Value::Object(o);
    Ok(s)
}

fn json_u64(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

fn json_str(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(str::to_string)
        .filter(|s| !s.is_empty())
}

fn parse_vmess(link: &str) -> Result<Server> {
    let body = link
        .split_once("://")
        .map(|(_, r)| r)
        .ok_or_else(|| Error::InvalidLink("пустая ссылка".into()))?;
    let body = body.split('#').next().unwrap_or(body);
    let raw = b64_decode(body).ok_or_else(|| Error::InvalidLink("vmess: не base64".into()))?;
    let v: Value = serde_json::from_slice(&raw)?;

    let host = json_str(&v, "add").ok_or(Error::MissingField("add"))?;
    let port = v
        .get("port")
        .and_then(json_u64)
        .and_then(|p| u16::try_from(p).ok())
        .ok_or(Error::MissingField("port"))?;
    let uuid = json_str(&v, "id").ok_or(Error::MissingField("id"))?;
    let alter_id = v.get("aid").and_then(json_u64).unwrap_or(0);
    let security = json_str(&v, "scy").unwrap_or_else(|| "auto".into());
    let name = json_str(&v, "ps");

    // Приводим к тем же параметрам, что и у URL-ссылок.
    let mut params = Params::new();
    let mut set = |k: &str, src: &str| {
        if let Some(val) = json_str(&v, src) {
            params.insert(k.to_string(), val);
        }
    };
    set("type", "net");
    set("host", "host");
    set("path", "path");
    set("sni", "sni");
    set("alpn", "alpn");
    set("fp", "fp");
    if json_str(&v, "tls").as_deref() == Some("tls") {
        params.insert("security".into(), "tls".into());
    }
    // vmess: path для grpc лежит в path, host — в host.
    let (transport, tdesc) = transport_from(&params)?;
    let (tls, sdesc) = tls_from(&params, &host, false)?;

    let mut o = base_outbound("vmess", &host, port);
    o.insert("uuid".into(), json!(uuid));
    o.insert("security".into(), json!(security));
    o.insert("alter_id".into(), json!(alter_id));
    o.insert("packet_encoding".into(), json!("xudp"));
    if let Some(tls) = tls {
        o.insert("tls".into(), tls);
    }
    if let Some(t) = transport {
        o.insert("transport".into(), t);
    }

    let mut s = blank_server(Protocol::Vmess, name, &host, port);
    s.transport = describe(sdesc, &tdesc);
    s.outbound = Value::Object(o);
    Ok(s)
}

fn parse_trojan(link: &str) -> Result<Server> {
    let Parsed { url, params, name } = parse_url(link)?;
    let host = host_of(&url)?;
    let port = url.port().ok_or(Error::MissingField("port"))?;
    let password = pct_decode(url.username());
    if password.is_empty() {
        return Err(Error::MissingField("password"));
    }
    let (transport, tdesc) = transport_from(&params)?;
    let (tls, sdesc) = tls_from(&params, &host, true)?;

    let mut o = base_outbound("trojan", &host, port);
    o.insert("password".into(), json!(password));
    if let Some(tls) = tls {
        o.insert("tls".into(), tls);
    }
    if let Some(t) = transport {
        o.insert("transport".into(), t);
    }

    let mut s = blank_server(Protocol::Trojan, name, &host, port);
    s.transport = describe(sdesc, &tdesc);
    s.outbound = Value::Object(o);
    Ok(s)
}

/// Делит "host:port" (с поддержкой [ipv6]:port).
fn split_host_port(s: &str) -> Option<(String, u16)> {
    let s = s.trim().trim_end_matches('/');
    let (host, port) = s.rsplit_once(':')?;
    let port: u16 = port.parse().ok()?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() {
        return None;
    }
    Some((host.to_string(), port))
}

fn parse_shadowsocks(link: &str) -> Result<Server> {
    let body = &link["ss://".len()..];
    let (body, frag) = match body.split_once('#') {
        Some((b, f)) => (b, Some(pct_decode(f))),
        None => (body, None),
    };
    let name = frag.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

    let (method, password, hostport, query) = if let Some((userinfo, rest)) = body.rsplit_once('@') {
        // SIP002: ss://userinfo@host:port/?plugin=...
        let (hp, query) = match rest.split_once('?') {
            Some((h, q)) => (h, Some(q)),
            None => (rest, None),
        };
        let creds = if userinfo.contains(':') {
            pct_decode(userinfo)
        } else {
            let decoded = b64_decode(&pct_decode(userinfo))
                .ok_or_else(|| Error::InvalidLink("ss: userinfo не base64".into()))?;
            String::from_utf8(decoded).map_err(|_| Error::InvalidLink("ss: userinfo не utf-8".into()))?
        };
        let (m, p) = creds
            .split_once(':')
            .ok_or_else(|| Error::InvalidLink("ss: ожидалось method:password".into()))?;
        (m.to_string(), p.to_string(), hp.to_string(), query.map(str::to_string))
    } else {
        // Legacy: ss://base64(method:password@host:port)
        let b = body.split('?').next().unwrap_or(body);
        let decoded = b64_decode(b).ok_or_else(|| Error::InvalidLink("ss: не base64".into()))?;
        let text = String::from_utf8(decoded).map_err(|_| Error::InvalidLink("ss: не utf-8".into()))?;
        let (creds, hp) = text
            .rsplit_once('@')
            .ok_or_else(|| Error::InvalidLink("ss: нет @".into()))?;
        let (m, p) = creds
            .split_once(':')
            .ok_or_else(|| Error::InvalidLink("ss: ожидалось method:password".into()))?;
        (m.to_string(), p.to_string(), hp.to_string(), None)
    };

    if let Some(q) = &query {
        if q.contains("plugin=") {
            return Err(Error::Unsupported("плагины Shadowsocks (obfs/v2ray-plugin)".into()));
        }
    }
    let (host, port) = split_host_port(&hostport).ok_or_else(|| Error::InvalidLink("ss: host:port".into()))?;

    let mut o = base_outbound("shadowsocks", &host, port);
    o.insert("method".into(), json!(method));
    o.insert("password".into(), json!(password));

    let mut s = blank_server(Protocol::Shadowsocks, name, &host, port);
    s.transport = method.to_string();
    s.outbound = Value::Object(o);
    Ok(s)
}

fn parse_hysteria2(link: &str) -> Result<Server> {
    // url::Url не любит "hy2://user:pass@host:port,1000-2000", поэтому режем мульти-порты.
    let normalized = link.replacen("hy2://", "hysteria2://", 1);
    let Parsed { url, params, name } = parse_url(&normalized)?;
    let host = host_of(&url)?;
    let port = url.port().unwrap_or(443);
    let mut password = pct_decode(url.username());
    if let Some(p) = url.password() {
        password = format!("{password}:{}", pct_decode(p));
    }
    if password.is_empty() {
        return Err(Error::MissingField("password"));
    }
    let sni = param(&params, &["sni"]).map(pct_decode).unwrap_or_else(|| host.clone());
    let mut tls = Map::new();
    tls.insert("enabled".into(), json!(true));
    tls.insert("server_name".into(), json!(sni));
    if truthy(param(&params, &["insecure", "allowInsecure"])) {
        tls.insert("insecure".into(), json!(true));
    }
    if let Some(alpn) = param(&params, &["alpn"]) {
        let list: Vec<String> = pct_decode(alpn).split(',').map(|s| s.trim().to_string()).collect();
        tls.insert("alpn".into(), json!(list));
    }

    let mut o = base_outbound("hysteria2", &host, port);
    o.insert("password".into(), json!(password));
    o.insert("tls".into(), Value::Object(tls));
    if let Some(kind) = param(&params, &["obfs"]) {
        if kind != "salamander" {
            return Err(Error::Unsupported(format!("hysteria2 obfs=«{kind}»")));
        }
        let pw = param(&params, &["obfs-password"]).ok_or(Error::MissingField("obfs-password"))?;
        o.insert("obfs".into(), json!({ "type": "salamander", "password": pct_decode(pw) }));
    }

    let mut s = blank_server(Protocol::Hysteria2, name, &host, port);
    s.transport = "quic".into();
    s.outbound = Value::Object(o);
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: &str = "b831381d-6324-4d53-ad4f-8cda48b30811";

    #[test]
    fn vless_reality() {
        let link = format!(
            "vless://{UUID}@203.0.113.7:443?encryption=none&flow=xtls-rprx-vision&security=reality&sni=www.microsoft.com&fp=chrome&pbk=PUBKEY123&sid=ab12&type=tcp#Aegis%20%F0%9F%87%A9%F0%9F%87%AA"
        );
        let s = parse_link(&link, None).unwrap();
        assert_eq!(s.protocol, Protocol::Vless);
        assert_eq!(s.host, "203.0.113.7");
        assert_eq!(s.port, 443);
        assert_eq!(s.name, "Aegis 🇩🇪");
        assert_eq!(s.transport, "reality · tcp");
        let o = &s.outbound;
        assert_eq!(o["type"], "vless");
        assert_eq!(o["uuid"], UUID);
        assert_eq!(o["flow"], "xtls-rprx-vision");
        assert_eq!(o["tls"]["server_name"], "www.microsoft.com");
        assert_eq!(o["tls"]["reality"]["public_key"], "PUBKEY123");
        assert_eq!(o["tls"]["reality"]["short_id"], "ab12");
        assert_eq!(o["tls"]["utls"]["fingerprint"], "chrome");
        assert!(o.get("transport").is_none());
    }

    #[test]
    fn vless_reality_requires_pbk() {
        let link = format!("vless://{UUID}@1.2.3.4:443?security=reality&sni=x.com");
        assert!(matches!(parse_link(&link, None), Err(Error::MissingField(_))));
    }

    #[test]
    fn vless_ws_tls_and_ipv6() {
        let link = format!(
            "vless://{UUID}@[2001:db8::1]:8443?security=tls&type=ws&path=%2Fws%3Fed%3D2048&host=cdn.example.com&sni=cdn.example.com&alpn=h2,http/1.1#ws"
        );
        let s = parse_link(&link, Some("sub1".into())).unwrap();
        assert_eq!(s.host, "2001:db8::1");
        assert_eq!(s.sub_id.as_deref(), Some("sub1"));
        assert_eq!(s.outbound["transport"]["type"], "ws");
        assert_eq!(s.outbound["transport"]["path"], "/ws?ed=2048");
        assert_eq!(s.outbound["transport"]["headers"]["Host"], "cdn.example.com");
        assert_eq!(s.outbound["tls"]["alpn"], json!(["h2", "http/1.1"]));
        assert_eq!(s.transport, "tls · ws");
    }

    #[test]
    fn vless_xhttp_is_unsupported() {
        let link = format!("vless://{UUID}@1.2.3.4:443?security=tls&type=xhttp");
        assert!(matches!(parse_link(&link, None), Err(Error::Unsupported(_))));
    }

    #[test]
    fn vmess_json() {
        let json = r#"{"v":"2","ps":"vm test","add":"vm.example.com","port":"443","id":"b831381d-6324-4d53-ad4f-8cda48b30811","aid":"0","scy":"auto","net":"ws","type":"none","host":"vm.example.com","path":"/p","tls":"tls","sni":"vm.example.com"}"#;
        let link = format!("vmess://{}", STANDARD.encode(json));
        let s = parse_link(&link, None).unwrap();
        assert_eq!(s.protocol, Protocol::Vmess);
        assert_eq!(s.name, "vm test");
        assert_eq!(s.port, 443);
        assert_eq!(s.outbound["alter_id"], 0);
        assert_eq!(s.outbound["transport"]["path"], "/p");
        assert_eq!(s.outbound["tls"]["server_name"], "vm.example.com");
    }

    #[test]
    fn trojan_defaults_to_tls() {
        let s = parse_link("trojan://p%40ss@t.example.com:443?sni=t.example.com#tj", None).unwrap();
        assert_eq!(s.outbound["password"], "p@ss");
        assert_eq!(s.outbound["tls"]["enabled"], true);
        assert_eq!(s.name, "tj");
    }

    #[test]
    fn shadowsocks_sip002_and_legacy() {
        let userinfo = URL_SAFE_NO_PAD.encode("chacha20-ietf-poly1305:secret");
        let s = parse_link(&format!("ss://{userinfo}@198.51.100.2:8388#ss1"), None).unwrap();
        assert_eq!(s.outbound["method"], "chacha20-ietf-poly1305");
        assert_eq!(s.outbound["password"], "secret");
        assert_eq!(s.port, 8388);

        let legacy = STANDARD.encode("aes-256-gcm:pw@198.51.100.3:9999");
        let s = parse_link(&format!("ss://{legacy}#old"), None).unwrap();
        assert_eq!(s.host, "198.51.100.3");
        assert_eq!(s.outbound["method"], "aes-256-gcm");
    }

    #[test]
    fn shadowsocks_plugin_rejected() {
        let userinfo = URL_SAFE_NO_PAD.encode("aes-128-gcm:pw");
        let r = parse_link(&format!("ss://{userinfo}@1.2.3.4:1/?plugin=obfs-local"), None);
        assert!(matches!(r, Err(Error::Unsupported(_))));
    }

    #[test]
    fn hysteria2_with_obfs() {
        let s = parse_link(
            "hy2://secret@h.example.com:8443?sni=h.example.com&obfs=salamander&obfs-password=pw&insecure=1#hy",
            None,
        )
        .unwrap();
        assert_eq!(s.protocol, Protocol::Hysteria2);
        assert_eq!(s.outbound["password"], "secret");
        assert_eq!(s.outbound["obfs"]["type"], "salamander");
        assert_eq!(s.outbound["tls"]["insecure"], true);
    }

    #[test]
    fn unknown_scheme_and_garbage() {
        assert!(matches!(parse_link("http://example.com", None), Err(Error::UnsupportedScheme(_))));
        assert!(parse_link("not a link", None).is_err());
    }

    #[test]
    fn id_is_stable() {
        assert_eq!(stable_id("abc"), stable_id("abc"));
        assert_ne!(stable_id("abc"), stable_id("abd"));
    }
}
