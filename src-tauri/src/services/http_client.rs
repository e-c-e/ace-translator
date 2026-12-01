//! 本地/内网地址的 HTTP 客户端构造。
//!
//! Windows 上 reqwest 会读取注册表里的系统代理（如 Clash 的 127.0.0.1:7897），
//! 且不解析 ProxyOverride 白名单，导致 `localhost` 请求被代理转发并返回 502。

use reqwest::ClientBuilder;

pub fn is_local_endpoint(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();

    if host == "localhost" || host == "::1" || host.ends_with(".local") {
        return true;
    }

    let octets: Vec<u8> = host
        .split('.')
        .filter_map(|part| part.parse::<u8>().ok())
        .collect();
    if octets.len() != 4 {
        return false;
    }
    match octets[0] {
        127 | 10 => true,
        192 => octets[1] == 168,
        172 => (16..=31).contains(&octets[1]),
        _ => false,
    }
}

pub fn builder_for(url: &str) -> ClientBuilder {
    if is_local_endpoint(url) {
        ClientBuilder::new().no_proxy()
    } else {
        ClientBuilder::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_local_endpoints() {
        assert!(is_local_endpoint("http://localhost:8880/v1/audio/speech"));
        assert!(is_local_endpoint("http://127.0.0.1:11434/api/chat"));
        assert!(is_local_endpoint("http://[::1]:8080/v1/chat/completions"));
        assert!(is_local_endpoint("http://192.168.1.20:5000/v1"));
        assert!(is_local_endpoint("http://172.20.0.5:5000/v1"));
        assert!(is_local_endpoint("http://10.1.2.3:5000/v1"));
    }

    #[test]
    fn ignores_public_endpoints() {
        assert!(!is_local_endpoint("https://api.openai.com/v1/chat/completions"));
        assert!(!is_local_endpoint("https://172.40.0.1/v1"));
        assert!(!is_local_endpoint("not a url"));
    }
}
