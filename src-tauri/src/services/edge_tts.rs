//! 微软 Edge「大声朗读」语音合成（免费、无需 Key，非官方接口）。

use base64::{engine::general_purpose, Engine as _};
use futures::{SinkExt, StreamExt};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

const TRUSTED_CLIENT_TOKEN: &str = "6A5AA1D4EAFF4E9FB37E23D68491D6F4";
const CHROMIUM_VERSION: &str = "130.0.2849.68";
const OUTPUT_FORMAT: &str = "audio-24khz-48kbitrate-mono-mp3";
const WIN_EPOCH_SECONDS: u64 = 11_644_473_600;
const SYNTHESIS_TIMEOUT_SECONDS: u64 = 30;

pub struct EdgeSpeech {
    pub audio_base64: String,
    pub audio_bytes: usize,
}

/// Sec-MS-GEC 令牌：每 5 分钟变化一次，用于通过服务端的时间校验。
fn sec_ms_gec(now_seconds: u64) -> String {
    let total = now_seconds + WIN_EPOCH_SECONDS;
    let ticks = (total - total % 300) * 10_000_000;
    let digest = ring::digest::digest(
        &ring::digest::SHA256,
        format!("{ticks}{TRUSTED_CLIENT_TOKEN}").as_bytes(),
    );
    digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect()
}

fn connection_id() -> String {
    let rng = ring::rand::SystemRandom::new();
    let mut bytes = [0u8; 16];
    if ring::rand::SecureRandom::fill(&rng, &mut bytes).is_err() {
        return "00000000000000000000000000000000".to_string();
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unix_now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn build_endpoint(base_url: &str, gec: &str, conn_id: &str) -> String {
    let base = base_url.trim();
    let scheme_fixed = if let Some(rest) = base.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = base.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        base.to_string()
    };
    let base = scheme_fixed.trim_end_matches('/');
    format!(
        "{base}?TrustedClientToken={TRUSTED_CLIENT_TOKEN}&Sec-MS-GEC={gec}&Sec-MS-GEC-Version=1-{CHROMIUM_VERSION}&ConnectionId={conn_id}"
    )
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn lang_from_voice(voice: &str) -> String {
    let parts: Vec<&str> = voice.split('-').collect();
    if parts.len() >= 2 {
        format!("{}-{}", parts[0], parts[1])
    } else {
        "zh-CN".to_string()
    }
}

fn is_valid_voice(voice: &str) -> bool {
    !voice.is_empty()
        && voice
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn build_ssml(voice: &str, text: &str) -> String {
    format!(
        "<speak version='1.0' xmlns='http://www.w3.org/2001/10/synthesis' xml:lang='{}'><voice name='{}'>{}</voice></speak>",
        lang_from_voice(voice),
        escape_xml(voice),
        escape_xml(text)
    )
}

fn synth_message(request_id: &str, timestamp: &str, content_type: &str, path: &str, body: &str) -> String {
    format!(
        "X-RequestId:{request_id}\r\nContent-Type:{content_type}\r\nX-Timestamp:{timestamp}\r\nPath:{path}\r\n\r\n{body}"
    )
}

fn extract_audio_payload(frame: &[u8]) -> Option<&[u8]> {
    if frame.len() < 2 {
        return None;
    }
    let header_len = u16::from_be_bytes([frame[0], frame[1]]) as usize;
    if frame.len() < 2 + header_len {
        return None;
    }
    Some(&frame[2 + header_len..])
}

pub async fn synthesize(
    base_url: &str,
    voice: &str,
    text: &str,
) -> Result<EdgeSpeech, String> {
    if !is_valid_voice(voice) {
        return Err("音色名称无效，只能包含字母、数字、- 和 _（例如 zh-CN-XiaoxiaoNeural）".to_string());
    }

    let gec = sec_ms_gec(unix_now_seconds());
    let conn_id = connection_id();
    let endpoint = build_endpoint(base_url, &gec, &conn_id);
    let ssml = build_ssml(voice, text);

    let mut request = endpoint
        .as_str()
        .into_client_request()
        .map_err(|e| format!("构建 WebSocket 请求失败: {e}"))?;
    let headers = request.headers_mut();
    headers.insert("Pragma", HeaderValue::from_static("no-cache"));
    headers.insert("Cache-Control", HeaderValue::from_static("no-cache"));
    headers.insert(
        "Origin",
        HeaderValue::from_static("chrome-extension://jdiccldimpdaibmpdkjnbmckianbfold"),
    );
    headers.insert(
        "User-Agent",
        HeaderValue::from_static(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36 Edg/130.0.0.0",
        ),
    );

    let audio = tokio::time::timeout(
        Duration::from_secs(SYNTHESIS_TIMEOUT_SECONDS),
        async move {
            let (mut socket, _) = tokio_tungstenite::connect_async(request)
                .await
                .map_err(|e| format!("连接 Edge 朗读服务失败（可能被网络或代理拦截）: {e}"))?;

            let config = format!(
                "{{\"context\":{{\"synthesis\":{{\"audio\":{{\"metadataoptions\":{{\"sentenceBoundaryEnabled\":\"false\",\"wordBoundaryEnabled\":\"false\"}},\"outputFormat\":\"{OUTPUT_FORMAT}\"}}}}}}}}"
            );
            socket
                .send(Message::Text(synth_message(
                    &conn_id,
                    "1970-01-01T00:00:00.000Z",
                    "application/json; charset=utf-8",
                    "speech.config",
                    &config,
                )))
                .await
                .map_err(|e| format!("发送语音配置失败: {e}"))?;

            let timestamp = chrono::Utc::now().format("%a, %d %b %Y %H:%M:%S GMT").to_string();
            socket
                .send(Message::Text(synth_message(
                    &conn_id,
                    &timestamp,
                    "application/ssml+xml",
                    "ssml",
                    &ssml,
                )))
                .await
                .map_err(|e| format!("发送合成请求失败: {e}"))?;

            let mut audio_bytes: Vec<u8> = Vec::new();
            loop {
                let Some(message) = socket.next().await else {
                    break;
                };
                let message = message.map_err(|e| format!("读取合成结果失败: {e}"))?;
                match message {
                    Message::Binary(frame) => {
                        if let Some(payload) = extract_audio_payload(&frame) {
                            audio_bytes.extend_from_slice(payload);
                        }
                    }
                    Message::Text(text) => {
                        if text.contains("Path:turn.end") {
                            break;
                        }
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }

            let _ = socket.close(None).await;

            if audio_bytes.is_empty() {
                return Err("合成结果为空，未获取到音频数据".to_string());
            }
            Ok(audio_bytes)
        },
    )
    .await
    .map_err(|_| format!("Edge 语音合成超时（>{SYNTHESIS_TIMEOUT_SECONDS}s）"))??;

    Ok(EdgeSpeech {
        audio_base64: general_purpose::STANDARD.encode(&audio),
        audio_bytes: audio.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_stable_gec_token() {
        // 同一 5 分钟窗口内令牌稳定；1_700_000_000 与 1_700_000_050 落在同一窗口
        let first = sec_ms_gec(1_700_000_000);
        let second = sec_ms_gec(1_700_000_050);
        assert_eq!(first, second);
        assert_eq!(first.len(), 64);
        assert!(first
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()));
        // 1_700_000_300 已进入下一个窗口
        assert_ne!(first, sec_ms_gec(1_700_000_300));
    }

    #[test]
    fn escapes_ssml_and_detects_language() {
        let ssml = build_ssml("zh-CN-XiaoxiaoNeural", "a & b <c> \"d\"");
        assert!(ssml.contains("xml:lang='zh-CN'"));
        assert!(ssml.contains("a &amp; b &lt;c&gt; &quot;d&quot;"));
        assert_eq!(lang_from_voice("en-US-AriaNeural"), "en-US");
        assert_eq!(lang_from_voice("unknown"), "zh-CN");
    }

    #[test]
    fn rejects_invalid_voice_names() {
        assert!(is_valid_voice("zh-CN-XiaoxiaoNeural"));
        assert!(!is_valid_voice("zh-CN-XiaoxiaoNeural'/><x"));
        assert!(!is_valid_voice(""));
    }

    #[test]
    fn builds_wss_endpoint_from_https_base() {
        let endpoint = build_endpoint(
            "https://speech.platform.bing.com/consumer/speech/synthesize/readaloud/edge/v1",
            "ABC",
            "CID",
        );
        assert!(endpoint.starts_with("wss://speech.platform.bing.com/consumer/speech/synthesize/readaloud/edge/v1?"));
        assert!(endpoint.contains("Sec-MS-GEC=ABC"));
        assert!(endpoint.contains("ConnectionId=CID"));
    }

    #[test]
    fn skips_binary_frame_header() {
        let mut frame = vec![0x00, 0x04];
        frame.extend_from_slice(b"hdr\n");
        frame.extend_from_slice(b"AUDIO");
        assert_eq!(extract_audio_payload(&frame), Some(&b"AUDIO"[..]));
        assert_eq!(extract_audio_payload(&[0x00]), None);
    }
}
