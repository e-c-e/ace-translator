use crate::config::providers;
use crate::config::providers::SpeechProtocol;
use crate::services::edge_tts;
use base64::{engine::general_purpose, Engine as _};
use reqwest::header::CONTENT_TYPE;
use reqwest::Response;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const DEFAULT_API_URL: &str = "https://api.openai.com/v1/chat/completions";
const REQUEST_TIMEOUT_SECONDS: u64 = 30;
// Gemini TTS 长文本合成较慢，给更宽的超时
const GEMINI_REQUEST_TIMEOUT_SECONDS: u64 = 120;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechProviderConfig {
    pub provider_name: String,
    pub enabled: bool,
    pub api_key: String,
    pub model: String,
    pub base_url: Option<String>,
    pub voice: String,
    pub audio_format: String,
}

#[derive(Debug, Clone)]
pub struct SpeechRequestDebug {
    pub success: bool,
    pub status_code: u16,
    pub response_time_ms: u64,
    pub request_payload: Value,
    pub raw_response: Option<Value>,
    pub audio_base64: Option<String>,
    pub error: Option<String>,
}

pub fn normalize_chat_completions_url(base_url: &str) -> String {
    let trimmed = base_url.trim();
    if trimmed.is_empty() {
        return DEFAULT_API_URL.to_string();
    }

    let normalized = trimmed.trim_end_matches('/');
    if normalized.contains("/chat/completions") {
        return normalized.to_string();
    }
    if normalized.ends_with("/v1") {
        return format!("{normalized}/chat/completions");
    }
    if let Ok(parsed) = reqwest::Url::parse(normalized) {
        let path = parsed.path().trim_end_matches('/');
        if path.is_empty() || path == "/" {
            return format!("{normalized}/v1/chat/completions");
        }
    }

    normalized.to_string()
}

struct ResolvedSpeechRequest {
    url: String,
    payload: Value,
    protocol: SpeechProtocol,
}

fn resolve_speech_request(config: &SpeechProviderConfig, text: &str) -> ResolvedSpeechRequest {
    let model = if config.model.trim().is_empty() {
        providers::speech_default_model_for_provider(&config.provider_name)
            .unwrap_or("")
            .to_string()
    } else {
        config.model.trim().to_string()
    };
    let voice = if config.voice.trim().is_empty() {
        providers::speech_default_voice_for_provider(&config.provider_name)
            .unwrap_or(providers::DEFAULT_XIAOMI_TTS_VOICE)
            .to_string()
    } else {
        config.voice.trim().to_string()
    };
    let audio_format = if config.audio_format.trim().is_empty() {
        providers::speech_default_audio_format_for_provider(&config.provider_name)
            .unwrap_or(providers::DEFAULT_TTS_AUDIO_FORMAT)
            .to_string()
    } else {
        config.audio_format.trim().to_string()
    };

    let protocol = providers::speech_protocol_for_provider(&config.provider_name);
    let base_url = config
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| providers::speech_default_base_url_for_provider(&config.provider_name))
        .unwrap_or(DEFAULT_API_URL);

    let (url, payload) = match protocol {
        SpeechProtocol::ChatAudio => (
            normalize_chat_completions_url(base_url),
            json!({
                "model": model,
                "messages": [
                    {
                        "role": "assistant",
                        "content": text
                    }
                ],
                "audio": {
                    "voice": voice,
                    "format": audio_format
                },
                "stream": false
            }),
        ),
        SpeechProtocol::AudioSpeech => (
            normalize_audio_speech_url(base_url),
            json!({
                "model": model,
                "input": text,
                "voice": voice,
                "response_format": audio_format,
                "stream": false
            }),
        ),
        SpeechProtocol::GeminiInteractions => (
            normalize_gemini_interactions_url(base_url),
            json!({
                "model": model,
                "input": [{
                    "type": "user_input",
                    "content": [{ "type": "text", "text": text }]
                }],
                "response_format": {
                    "type": "audio",
                    "mime_type": "audio/wav"
                },
                "generation_config": {
                    "speech_config": [{ "voice": voice }]
                },
                "stream": false
            }),
        ),
        // Edge 朗读走 WebSocket，这里的 url/payload 仅用于调试展示
        SpeechProtocol::EdgeReadAloud => (
            base_url.trim_end_matches('/').to_string(),
            json!({
                "protocol": "edge-read-aloud",
                "voice": voice,
                "output_format": "audio-24khz-48kbitrate-mono-mp3",
                "text_length": text.chars().count()
            }),
        ),
    };

    ResolvedSpeechRequest {
        url,
        payload,
        protocol,
    }
}

fn normalize_audio_speech_url(base_url: &str) -> String {
    let normalized = base_url.trim().trim_end_matches('/');
    if normalized.contains("/audio/speech") {
        return normalized.to_string();
    }
    if normalized.ends_with("/v1") || normalized.ends_with("/v4") {
        return format!("{normalized}/audio/speech");
    }
    normalized.to_string()
}

fn normalize_gemini_interactions_url(base_url: &str) -> String {
    let normalized = base_url.trim().trim_end_matches('/');
    if normalized.ends_with("/interactions") {
        return normalized.to_string();
    }
    if normalized.ends_with("/v1beta") || normalized.ends_with("/v1alpha") {
        return format!("{normalized}/interactions");
    }
    if let Ok(parsed) = reqwest::Url::parse(normalized) {
        if parsed.path().trim_end_matches('/').is_empty() {
            return format!("{normalized}/v1beta/interactions");
        }
    }
    normalized.to_string()
}

pub async fn synthesize_openai_speech(
    config: &SpeechProviderConfig,
    text: &str,
) -> SpeechRequestDebug {
    if providers::speech_protocol_for_provider(&config.provider_name)
        == SpeechProtocol::EdgeReadAloud
    {
        return synthesize_edge_read_aloud(config, text).await;
    }

    let request = resolve_speech_request(config, text);

    let timeout_seconds = match request.protocol {
        SpeechProtocol::GeminiInteractions => GEMINI_REQUEST_TIMEOUT_SECONDS,
        _ => REQUEST_TIMEOUT_SECONDS,
    };
    let client = match crate::services::http_client::builder_for(&request.url)
        .timeout(Duration::from_secs(timeout_seconds))
        .build()
    {
        Ok(client) => client,
        Err(e) => {
            return SpeechRequestDebug {
                success: false,
                status_code: 0,
                response_time_ms: 0,
                request_payload: request.payload,
                raw_response: None,
                audio_base64: None,
                error: Some(format!("构建 HTTP 客户端失败: {e}")),
            };
        }
    };

    let mut builder = client
        .post(&request.url)
        .header("Content-Type", "application/json");
    let api_key = config.api_key.trim();
    if !api_key.is_empty() {
        builder = match request.protocol {
            SpeechProtocol::GeminiInteractions => builder.header("x-goog-api-key", api_key),
            _ => builder
                .header("Authorization", format!("Bearer {api_key}"))
                .header("api-key", api_key),
        };
    }

    let started_at = Instant::now();
    let response = builder.json(&request.payload).send().await;
    let response_time_ms = started_at.elapsed().as_millis() as u64;

    match response {
        Ok(resp) => {
            let status_code = resp.status().as_u16();
            match request.protocol {
                SpeechProtocol::ChatAudio => {
                    handle_json_audio_response(
                        resp,
                        status_code,
                        request.payload,
                        response_time_ms,
                        extract_chat_audio_base64,
                        "响应中未找到音频数据（choices[0].message.audio.data）",
                        false,
                    )
                    .await
                }
                SpeechProtocol::AudioSpeech => {
                    handle_audio_speech_response(
                        resp,
                        status_code,
                        request.payload,
                        response_time_ms,
                    )
                    .await
                }
                SpeechProtocol::GeminiInteractions => {
                    handle_json_audio_response(
                        resp,
                        status_code,
                        request.payload,
                        response_time_ms,
                        extract_gemini_audio_base64,
                        "响应中未找到音频数据（steps[].content[].data）",
                        true,
                    )
                    .await
                }
                SpeechProtocol::EdgeReadAloud => synthesize_edge_read_aloud(config, text).await,
            }
        }
        Err(e) => SpeechRequestDebug {
            success: false,
            status_code: 0,
            response_time_ms,
            request_payload: request.payload,
            raw_response: None,
            audio_base64: None,
            error: Some(e.to_string()),
        },
    }
}

/// 本地/内网语音服务连不上时，补一句可操作的中文提示。
pub fn local_endpoint_error_hint(
    status_code: u16,
    base_url: Option<&str>,
    error: Option<String>,
) -> Option<String> {
    let Some(error) = error else {
        return None;
    };
    let Some(base_url) = base_url else {
        return Some(error);
    };
    if status_code != 0 || !crate::services::http_client::is_local_endpoint(base_url) {
        return Some(error);
    }

    let hint = if error.contains("10061") || error.to_ascii_lowercase().contains("refused") {
        "本地语音服务未启动或端口不正确"
    } else {
        "无法连接本地语音服务"
    };
    Some(format!("{error}\n提示：{hint}（{base_url}）"))
}

async fn synthesize_edge_read_aloud(
    config: &SpeechProviderConfig,
    text: &str,
) -> SpeechRequestDebug {
    let base_url = config
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| providers::speech_default_base_url_for_provider(&config.provider_name))
        .unwrap_or(providers::DEFAULT_EDGE_TTS_BASE_URL);
    let voice = if config.voice.trim().is_empty() {
        providers::speech_default_voice_for_provider(&config.provider_name)
            .unwrap_or(providers::DEFAULT_EDGE_TTS_VOICE)
            .to_string()
    } else {
        config.voice.trim().to_string()
    };

    let payload = json!({
        "protocol": "edge-read-aloud",
        "voice": voice,
        "output_format": "audio-24khz-48kbitrate-mono-mp3",
        "text_length": text.chars().count()
    });

    let started_at = Instant::now();
    let result = edge_tts::synthesize(base_url, &voice, text).await;
    let response_time_ms = started_at.elapsed().as_millis() as u64;

    match result {
        Ok(speech) => SpeechRequestDebug {
            success: true,
            status_code: 101,
            response_time_ms,
            request_payload: payload,
            raw_response: Some(json!({
                "binary": true,
                "content_type": "audio/mpeg",
                "size_bytes": speech.audio_bytes
            })),
            audio_base64: Some(speech.audio_base64),
            error: None,
        },
        Err(e) => SpeechRequestDebug {
            success: false,
            status_code: 0,
            response_time_ms,
            request_payload: payload,
            raw_response: None,
            audio_base64: None,
            error: Some(e),
        },
    }
}

async fn handle_json_audio_response(
    response: Response,
    status_code: u16,
    payload: Value,
    response_time_ms: u64,
    extract: fn(&Value) -> Option<String>,
    missing_hint: &str,
    redact_audio: bool,
) -> SpeechRequestDebug {
    let body_text = response.text().await.unwrap_or_default();
    let parsed_json = serde_json::from_str::<Value>(&body_text).ok();
    let is_success_status = (200..300).contains(&status_code);

    if !is_success_status {
        return SpeechRequestDebug {
            success: false,
            status_code,
            response_time_ms,
            request_payload: payload,
            raw_response: parsed_json,
            audio_base64: None,
            error: Some(body_text),
        };
    }

    let Some(raw_response) = parsed_json else {
        return SpeechRequestDebug {
            success: false,
            status_code,
            response_time_ms,
            request_payload: payload,
            raw_response: None,
            audio_base64: None,
            error: Some("响应不是有效 JSON，无法提取音频".to_string()),
        };
    };

    let audio_base64 = extract(&raw_response);
    if audio_base64.is_none() {
        return SpeechRequestDebug {
            success: false,
            status_code,
            response_time_ms,
            request_payload: payload,
            raw_response: Some(raw_response),
            audio_base64: None,
            error: Some(missing_hint.to_string()),
        };
    }

    let raw_response = if redact_audio {
        let mut redacted = raw_response;
        redact_audio_payload(&mut redacted);
        redacted
    } else {
        raw_response
    };

    SpeechRequestDebug {
        success: true,
        status_code,
        response_time_ms,
        request_payload: payload,
        raw_response: Some(raw_response),
        audio_base64,
        error: None,
    }
}

/// 避免把整段 base64 音频塞进设置页的调试面板
fn redact_audio_payload(value: &mut Value) {
    let Some(steps) = value.get_mut("steps").and_then(Value::as_array_mut) else {
        return;
    };
    for step in steps.iter_mut() {
        let Some(content) = step.get_mut("content").and_then(Value::as_array_mut) else {
            continue;
        };
        for part in content.iter_mut() {
            if part.get("type").and_then(Value::as_str) != Some("audio") {
                continue;
            }
            let data_len = part.get("data").and_then(Value::as_str).map(str::len);
            if let (Some(len), Some(object)) = (data_len, part.as_object_mut()) {
                object.insert(
                    "data".to_string(),
                    json!(format!("<base64 audio omitted, {len} chars>")),
                );
            }
        }
    }
}

async fn handle_audio_speech_response(
    response: Response,
    status_code: u16,
    payload: Value,
    response_time_ms: u64,
) -> SpeechRequestDebug {
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string());

    if !(200..300).contains(&status_code) {
        let body_text = response.text().await.unwrap_or_default();
        let parsed_json = serde_json::from_str::<Value>(&body_text).ok();
        return SpeechRequestDebug {
            success: false,
            status_code,
            response_time_ms,
            request_payload: payload,
            raw_response: parsed_json,
            audio_base64: None,
            error: Some(body_text),
        };
    }

    let audio_bytes = match response.bytes().await {
        Ok(bytes) => bytes,
        Err(e) => {
            return SpeechRequestDebug {
                success: false,
                status_code,
                response_time_ms,
                request_payload: payload,
                raw_response: None,
                audio_base64: None,
                error: Some(format!("读取音频响应失败: {e}")),
            };
        }
    };

    if audio_bytes.is_empty() {
        return SpeechRequestDebug {
            success: false,
            status_code,
            response_time_ms,
            request_payload: payload,
            raw_response: None,
            audio_base64: None,
            error: Some("响应为空，未获取到音频数据".to_string()),
        };
    }

    SpeechRequestDebug {
        success: true,
        status_code,
        response_time_ms,
        request_payload: payload,
        raw_response: Some(json!({
            "binary": true,
            "content_type": content_type,
            "size_bytes": audio_bytes.len()
        })),
        audio_base64: Some(general_purpose::STANDARD.encode(&audio_bytes)),
        error: None,
    }
}

fn extract_chat_audio_base64(raw_response: &Value) -> Option<String> {
    if let Some(data) = raw_response
        .pointer("/choices/0/message/audio/data")
        .and_then(|value| value.as_str())
    {
        return Some(data.to_string());
    }
    raw_response
        .pointer("/choices/0/delta/audio/data")
        .and_then(|value| value.as_str())
        .map(|value| value.to_string())
}

fn extract_gemini_audio_base64(raw_response: &Value) -> Option<String> {
    if let Some(data) = raw_response
        .pointer("/output_audio/data")
        .and_then(Value::as_str)
    {
        return Some(data.to_string());
    }

    let steps = raw_response.get("steps")?.as_array()?;
    for step in steps.iter().rev() {
        if step.get("type").and_then(Value::as_str) != Some("model_output") {
            continue;
        }
        let Some(content) = step.get("content").and_then(Value::as_array) else {
            continue;
        };
        for part in content.iter().rev() {
            if part.get("type").and_then(Value::as_str) != Some("audio") {
                continue;
            }
            if let Some(data) = part.get("data").and_then(Value::as_str) {
                return Some(data.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech_config(provider_name: &str) -> SpeechProviderConfig {
        SpeechProviderConfig {
            provider_name: provider_name.to_string(),
            enabled: true,
            api_key: "test-key".to_string(),
            model: String::new(),
            base_url: None,
            voice: String::new(),
            audio_format: String::new(),
        }
    }

    #[test]
    fn resolves_audio_speech_request_for_zhipu_preset() {
        let request = resolve_speech_request(&speech_config("zhipu"), "你好");

        assert_eq!(request.protocol, SpeechProtocol::AudioSpeech);
        assert_eq!(
            request.url,
            "https://open.bigmodel.cn/api/paas/v4/audio/speech"
        );
        assert_eq!(request.payload["model"], "glm-tts");
        assert_eq!(request.payload["input"], "你好");
        assert_eq!(request.payload["voice"], "tongtong");
        assert_eq!(request.payload["response_format"], "wav");
    }

    #[test]
    fn resolves_chat_audio_request_for_xiaomi_preset() {
        let request = resolve_speech_request(&speech_config("xiaomi"), "hello");

        assert_eq!(request.protocol, SpeechProtocol::ChatAudio);
        assert_eq!(
            request.url,
            "https://api.xiaomimimo.com/v1/chat/completions"
        );
        assert_eq!(request.payload["model"], "mimo-v2-tts");
        assert_eq!(request.payload["messages"][0]["content"], "hello");
        assert_eq!(request.payload["audio"]["voice"], "mimo_default");
        assert_eq!(request.payload["audio"]["format"], "wav");
    }

    #[test]
    fn resolves_gemini_interactions_request() {
        let request = resolve_speech_request(&speech_config("gemini"), "你好");

        assert_eq!(request.protocol, SpeechProtocol::GeminiInteractions);
        assert_eq!(
            request.url,
            "https://generativelanguage.googleapis.com/v1beta/interactions"
        );
        assert_eq!(request.payload["model"], "gemini-3.8-flash-tts");
        assert_eq!(request.payload["input"][0]["type"], "user_input");
        assert_eq!(request.payload["input"][0]["content"][0]["text"], "你好");
        assert_eq!(request.payload["response_format"]["type"], "audio");
        assert_eq!(request.payload["response_format"]["mime_type"], "audio/wav");
        assert_eq!(
            request.payload["generation_config"]["speech_config"][0]["voice"],
            "Kore"
        );
    }

    #[test]
    fn resolves_local_preset_as_audio_speech() {
        let request = resolve_speech_request(&speech_config("local"), "你好");

        assert_eq!(request.protocol, SpeechProtocol::AudioSpeech);
        assert_eq!(request.url, "http://localhost:8880/v1/audio/speech");
        assert_eq!(request.payload["model"], "kokoro");
        assert_eq!(request.payload["voice"], "af_heart");
        assert_eq!(request.payload["response_format"], "mp3");
    }

    #[test]
    fn resolves_edge_preset_as_read_aloud() {
        let request = resolve_speech_request(&speech_config("edge"), "你好");

        assert_eq!(request.protocol, SpeechProtocol::EdgeReadAloud);
        assert_eq!(request.payload["voice"], "zh-CN-XiaoxiaoNeural");
        assert_eq!(
            request.payload["output_format"],
            "audio-24khz-48kbitrate-mono-mp3"
        );
        assert_eq!(providers::speech_output_format("edge", "wav"), "mp3");
        assert_eq!(providers::speech_output_format("local", "wav"), "wav");
    }

    #[test]
    fn normalizes_gemini_interactions_urls() {
        assert_eq!(
            normalize_gemini_interactions_url("https://generativelanguage.googleapis.com/v1beta"),
            "https://generativelanguage.googleapis.com/v1beta/interactions"
        );
        assert_eq!(
            normalize_gemini_interactions_url("https://example.com/v1alpha/interactions/"),
            "https://example.com/v1alpha/interactions"
        );
    }

    #[test]
    fn extracts_gemini_audio_from_steps() {
        let response = json!({
            "steps": [
                { "type": "thought", "content": [{ "type": "text", "text": "..." }] },
                {
                    "type": "model_output",
                    "content": [
                        { "type": "text", "text": "hi" },
                        { "type": "audio", "mime_type": "audio/wav", "data": "QUJD" }
                    ]
                }
            ]
        });

        assert_eq!(
            extract_gemini_audio_base64(&response),
            Some("QUJD".to_string())
        );
        assert_eq!(extract_gemini_audio_base64(&json!({ "steps": [] })), None);
    }

    #[test]
    fn redacts_gemini_audio_in_debug_payload() {
        let mut response = json!({
            "steps": [{
                "type": "model_output",
                "content": [{ "type": "audio", "mime_type": "audio/wav", "data": "QUJD" }]
            }]
        });

        redact_audio_payload(&mut response);

        assert_eq!(
            response.pointer("/steps/0/content/0/data").and_then(Value::as_str),
            Some("<base64 audio omitted, 4 chars>")
        );
        assert_eq!(
            response.pointer("/steps/0/content/0/mime_type").and_then(Value::as_str),
            Some("audio/wav")
        );
    }

    #[test]
    fn normalizes_audio_speech_urls() {
        assert_eq!(
            normalize_audio_speech_url("https://open.bigmodel.cn/api/paas/v4"),
            "https://open.bigmodel.cn/api/paas/v4/audio/speech"
        );
        assert_eq!(
            normalize_audio_speech_url("https://example.com/v1/audio/speech/"),
            "https://example.com/v1/audio/speech"
        );
        assert_eq!(
            normalize_audio_speech_url("https://example.com/custom"),
            "https://example.com/custom"
        );
    }
}
