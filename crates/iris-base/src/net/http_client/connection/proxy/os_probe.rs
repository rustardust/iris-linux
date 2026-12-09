//! Best-effort OS desktop proxy configuration discovery (KDE `kioslaverc`)
//! cached with a 15s TTL.

use super::{OsProxySnapshot, parse_proxy_endpoint};

pub(super) fn probe_os_system_proxy() -> OsProxySnapshot {
    if let Some(snap) = probe_linux_kioslaverc() {
        return snap;
    }
    OsProxySnapshot::default()
}

fn format_host_port_proxy(scheme: &str, host: &str, port: &str) -> String {
    let h = host.trim();
    let p = port.trim();
    if h.contains(':') && !h.starts_with('[') {
        format!("{scheme}://[{h}]:{p}")
    } else {
        format!("{scheme}://{h}:{p}")
    }
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn parse_macos_scutil_output(text: &str) -> OsProxySnapshot {
    let mut kv = std::collections::BTreeMap::new();
    let mut exceptions = Vec::new();
    let mut in_exceptions = false;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.starts_with("ExceptionsList :") {
            in_exceptions = true;
            continue;
        }
        if in_exceptions {
            if line == "}" {
                in_exceptions = false;
            } else if let Some((_, val)) = line.split_once(':') {
                exceptions.push(val.trim());
            }
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            kv.insert(k.trim(), v.trim());
        }
    }
    let build = |en_key: &str, host_key: &str, port_key: &str, scheme: &str| {
        if kv.get(en_key).copied() != Some("1") {
            return None;
        }
        let h = *kv.get(host_key)?;
        let p = *kv.get(port_key)?;
        parse_proxy_endpoint(&format_host_port_proxy(scheme, h, p))
    };
    OsProxySnapshot {
        https: build("HTTPSEnable", "HTTPSProxy", "HTTPSPort", "http"),
        http: build("HTTPEnable", "HTTPProxy", "HTTPPort", "http"),
        socks: build("SOCKSEnable", "SOCKSProxy", "SOCKSPort", "socks5"),
        no_proxy: exceptions.join(","),
    }
}

#[cfg(target_os = "linux")]
fn probe_linux_kioslaverc() -> Option<OsProxySnapshot> {
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
        })?;
    let text = std::fs::read_to_string(config_dir.join("kioslaverc")).ok()?;
    let mut in_section = false;
    let mut proxy_type = 0u8;
    let mut https = None;
    let mut http = None;
    let mut socks = None;
    let mut no_proxy = String::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') {
            in_section = line.eq_ignore_ascii_case("[Proxy Settings]");
            continue;
        }
        if !in_section {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let val = v.trim();
        match k.trim() {
            "ProxyType" => proxy_type = val.parse().unwrap_or(0),
            "httpsProxy" => https = parse_kde_proxy_entry(val, "http"),
            "httpProxy" => http = parse_kde_proxy_entry(val, "http"),
            "socksProxy" => socks = parse_kde_proxy_entry(val, "socks5"),
            "NoProxyFor" => no_proxy = val.to_owned(),
            _ => {}
        }
    }
    if proxy_type != 1 {
        return None;
    }
    Some(OsProxySnapshot {
        https,
        http,
        socks,
        no_proxy,
    })
}

#[cfg(target_os = "linux")]
fn parse_kde_proxy_entry(raw: &str, default_scheme: &str) -> Option<super::ProxyEndpoint> {
    let trimmed = raw.trim();
    if let Some((h, p)) = trimmed.split_once(' ') {
        if h.contains("://") {
            return parse_proxy_endpoint(&format!("{}:{}", h.trim(), p.trim()));
        }
        return parse_proxy_endpoint(&format_host_port_proxy(default_scheme, h, p));
    }
    if trimmed.contains("://") {
        parse_proxy_endpoint(trimmed)
    } else {
        parse_proxy_endpoint(&format!("{default_scheme}://{trimmed}"))
    }
}
