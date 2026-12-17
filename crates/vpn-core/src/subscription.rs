//! Разбор тела подписки (v2ray-формат: base64 или обычный список ссылок)
//! и служебных HTTP-заголовков.

use crate::link::{b64_decode, parse_link};
use crate::model::Server;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SubscriptionMeta {
    pub title: Option<String>,
    pub upload: Option<u64>,
    pub download: Option<u64>,
    pub total: Option<u64>,
    pub expire: Option<u64>,
}

#[derive(Debug, Default)]
pub struct ParsedSubscription {
    pub servers: Vec<Server>,
    /// Человекочитаемые причины, по которым часть ссылок пропущена.
    pub skipped: Vec<String>,
}

pub fn parse_subscription_body(body: &str, sub_id: &str) -> ParsedSubscription {
    let text = body.trim().trim_start_matches('\u{feff}');
    let decoded;
    let text = if text.contains("://") {
        text
    } else if let Some(bytes) = b64_decode(text) {
        decoded = String::from_utf8_lossy(&bytes).into_owned();
        decoded.as_str()
    } else {
        text
    };

    let mut out = ParsedSubscription::default();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if !line.contains("://") {
            continue; // комментарии и служебные строки вроде "REMARKS=..."
        }
        match parse_link(line, Some(sub_id.to_string())) {
            Ok(s) => {
                if !out.servers.iter().any(|x| x.id == s.id) {
                    out.servers.push(s);
                }
            }
            Err(e) => {
                let scheme = line.split("://").next().unwrap_or("?");
                out.skipped.push(format!("{scheme}: {e}"));
            }
        }
    }
    out
}

/// "upload=0; download=123; total=456; expire=1700000000"
pub fn parse_userinfo(header: &str) -> SubscriptionMeta {
    let mut meta = SubscriptionMeta::default();
    for part in header.split(';') {
        let Some((k, v)) = part.split_once('=') else { continue };
        let Ok(n) = v.trim().parse::<u64>() else { continue };
        match k.trim() {
            "upload" => meta.upload = Some(n),
            "download" => meta.download = Some(n),
            "total" => meta.total = Some(n),
            "expire" => meta.expire = Some(n),
            _ => {}
        }
    }
    meta
}

/// `Profile-Title` бывает обычным текстом или `base64:...`.
pub fn parse_profile_title(header: &str) -> Option<String> {
    let h = header.trim();
    let title = if let Some(rest) = h.strip_prefix("base64:") {
        String::from_utf8(b64_decode(rest)?).ok()?
    } else {
        h.to_string()
    };
    let title = title.trim().to_string();
    (!title.is_empty()).then_some(title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;

    const A: &str = "vless://b831381d-6324-4d53-ad4f-8cda48b30811@1.2.3.4:443?security=reality&pbk=K&sid=1&sni=x.com#A";
    const B: &str = "trojan://pw@5.6.7.8:443?sni=t.com#B";

    #[test]
    fn base64_body() {
        let body = STANDARD.encode(format!("{A}\n{B}\n"));
        let p = parse_subscription_body(&body, "s1");
        assert_eq!(p.servers.len(), 2);
        assert!(p.servers.iter().all(|s| s.sub_id.as_deref() == Some("s1")));
        assert!(p.skipped.is_empty());
    }

    #[test]
    fn plain_body_with_junk_and_duplicates() {
        let body = format!("# comment\r\n{A}\r\n{A}\r\nvless://broken\r\nxhttp://x\r\n{B}");
        let p = parse_subscription_body(&body, "s");
        assert_eq!(p.servers.len(), 2);
        assert_eq!(p.skipped.len(), 2);
    }

    #[test]
    fn headers() {
        let m = parse_userinfo("upload=1; download=2; total=30; expire=1700000000");
        assert_eq!((m.upload, m.download, m.total, m.expire), (Some(1), Some(2), Some(30), Some(1700000000)));
        assert_eq!(parse_profile_title("base64:QWVnaXM=").as_deref(), Some("Aegis"));
        assert_eq!(parse_profile_title("  My VPN ").as_deref(), Some("My VPN"));
    }
}
