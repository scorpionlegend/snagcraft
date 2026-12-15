//! Optional local/cloud AI integrations with bring-your-own-key providers:
//! Ollama (local), OpenAI, Anthropic, Gemini, OpenRouter, or any
//! OpenAI-compatible endpoint for chat; whisper-cli (local) or an
//! OpenAI-compatible transcription endpoint for captions.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

// ------------------------------------------------------------ provider setup

/// Resolved AI settings (API key already fetched from the OS keychain).
#[derive(Clone, Debug)]
pub struct AiSettings {
    pub provider: String,
    pub model: String,
    pub endpoint: String,
    pub api_key: Option<String>,
}

pub fn default_endpoint(provider: &str) -> &'static str {
    match provider {
        "openai" => "https://api.openai.com/v1",
        "anthropic" => "https://api.anthropic.com/v1",
        "gemini" => "https://generativelanguage.googleapis.com/v1beta",
        "openrouter" => "https://openrouter.ai/api/v1",
        "abacus" => "https://routellm.abacus.ai/v1",
        "ollama" => "http://127.0.0.1:11434",
        "lmstudio" => "http://localhost:1234/v1",
        "llamacpp" => "http://localhost:8080/v1",
        "localai" => "http://localhost:8080/v1",
        "vllm" => "http://localhost:8000/v1",
        _ => "",
    }
}

/// Local providers run on your machine and never require an API key
/// (a key is still sent if you saved one, e.g. behind a proxy).
pub fn is_local_provider(provider: &str) -> bool {
    matches!(
        provider,
        "ollama" | "lmstudio" | "llamacpp" | "localai" | "vllm" | "custom"
    )
}

pub fn default_model(provider: &str) -> &'static str {
    match provider {
        "openai" => "gpt-4o-mini",
        "anthropic" => "claude-haiku-4-5",
        "gemini" => "gemini-2.0-flash",
        "openrouter" => "openrouter/auto",
        "abacus" => "route-llm",
        "ollama" => "llama3.2",
        _ => "",
    }
}

pub fn model_presets(provider: &str) -> &'static [&'static str] {
    match provider {
        "openai" => &["gpt-4o-mini", "gpt-4o", "gpt-4o-transcribe"],
        "anthropic" => &["claude-haiku-4-5", "claude-sonnet-4-5"],
        "gemini" => &["gemini-2.0-flash", "gemini-2.5-flash"],
        "openrouter" => &["openrouter/auto"],
        "abacus" => &["route-llm", "gpt-5.4", "claude-sonnet-4-6"],
        _ => &[],
    }
}

fn resolve_model(s: &AiSettings) -> String {
    if !s.model.trim().is_empty() {
        s.model.trim().to_string()
    } else if s.provider == "ollama" && is_local_ollama(s) {
        ollama_model().unwrap_or_else(|| default_model("ollama").into())
    } else {
        default_model(&s.provider).to_string()
    }
}

fn is_local_ollama(s: &AiSettings) -> bool {
    s.endpoint.trim().is_empty()
        || s.endpoint.contains("127.0.0.1")
        || s.endpoint.contains("localhost")
}

fn resolve_endpoint(s: &AiSettings) -> String {
    let ep = if s.endpoint.trim().is_empty() {
        default_endpoint(&s.provider).to_string()
    } else {
        s.endpoint.trim().trim_end_matches('/').to_string()
    };
    if ep.is_empty() {
        return ep;
    }
    ep.trim_end_matches('/').to_string()
}

pub struct ChatRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: serde_json::Value,
}
/// Build the per-provider chat request (pure, unit-testable).
pub fn build_chat_request(s: &AiSettings, prompt: &str) -> Result<ChatRequest, String> {
    let ep = resolve_endpoint(s);
    let model = resolve_model(s);
    let key = s.api_key.clone().unwrap_or_default();
    match s.provider.as_str() {
        "anthropic" => {
            if key.is_empty() {
                return Err("no API key saved for Anthropic (Settings)".into());
            }
            Ok(ChatRequest {
                url: format!("{ep}/messages"),
                headers: vec![
                    ("x-api-key".into(), key),
                    ("anthropic-version".into(), "2023-06-01".into()),
                ],
                body: serde_json::json!({
                    "model": model,
                    "max_tokens": 512,
                    "messages": [{"role": "user", "content": prompt}],
                }),
            })
        }
        "gemini" => {
            if key.is_empty() {
                return Err("no API key saved for Gemini (Settings)".into());
            }
            Ok(ChatRequest {
                url: format!("{ep}/models/{model}:generateContent?key={key}"),
                headers: vec![],
                body: serde_json::json!({
                    "contents": [{"parts": [{"text": prompt}]}],
                }),
            })
        }
        "ollama" => {
            // Local Ollama needs no key; Ollama Cloud / proxied instances do.
            let mut headers = vec![];
            if !key.is_empty() {
                headers.push(("Authorization".into(), format!("Bearer {key}")));
            }
            Ok(ChatRequest {
                url: format!("{ep}/api/generate"),
                headers,
                body: serde_json::json!({"model": model, "prompt": prompt, "stream": false}),
            })
        }
        // openai, openrouter, local OpenAI-compatible servers, custom
        _ => {
            if !is_local_provider(&s.provider) && key.is_empty() {
                return Err(format!("no API key saved for {} (Settings)", s.provider));
            }
            if ep.is_empty() {
                return Err("no endpoint configured for the custom provider".into());
            }
            let mut headers = vec![("Content-Type".into(), "application/json".into())];
            if !key.is_empty() {
                headers.push(("Authorization".into(), format!("Bearer {key}")));
            }
            Ok(ChatRequest {
                url: format!("{ep}/chat/completions"),
                headers,
                body: serde_json::json!({
                    "model": model,
                    "messages": [{"role": "user", "content": prompt}],
                }),
            })
        }
    }
}

fn parse_chat_reply(provider: &str, v: &serde_json::Value) -> Option<String> {
    match provider {
        "anthropic" => v
            .get("content")?
            .as_array()?
            .first()?
            .get("text")?
            .as_str()
            .map(|s| s.to_string()),
        "gemini" => v
            .get("candidates")?
            .as_array()?
            .first()?
            .get("content")?
            .get("parts")?
            .as_array()?
            .first()?
            .get("text")?
            .as_str()
            .map(|s| s.to_string()),
        "ollama" => v.get("response")?.as_str().map(|s| s.to_string()),
        _ => v
            .get("choices")?
            .as_array()?
            .first()?
            .get("message")?
            .get("content")?
            .as_str()
            .map(|s| s.to_string()),
    }
}

/// Ask an OpenAI-compatible local server what model it is serving.
pub fn discover_model(s: &AiSettings) -> Option<String> {
    let ep = resolve_endpoint(s);
    if ep.is_empty() {
        return None;
    }
    let mut call = ureq::get(format!("{ep}/models"));
    if let Some(key) = &s.api_key
        && !key.is_empty()
    {
        call = call.header("Authorization", format!("Bearer {key}"));
    }
    let mut resp = call.call().ok()?;
    let v: serde_json::Value = resp.body_mut().read_json().ok()?;
    v.get("data")?
        .as_array()?
        .first()?
        .get("id")?
        .as_str()
        .map(|x| x.to_string())
}

/// Send one chat prompt through the configured provider.
pub fn chat_text(s: &AiSettings, prompt: &str) -> Result<String, String> {
    // Local OpenAI-compatible servers: discover the loaded model if unset.
    let mut owned;
    let s = if s.model.trim().is_empty()
        && matches!(s.provider.as_str(), "lmstudio" | "llamacpp" | "localai" | "vllm")
    {
        owned = s.clone();
        if let Some(id) = discover_model(s) {
            owned.model = id;
        }
        &owned
    } else {
        s
    };
    let req = build_chat_request(s, prompt)?;
    let mut call = ureq::post(&req.url);
    for (k, v) in &req.headers {
        call = call.header(k.as_str(), v.as_str());
    }
    let mut resp = match call.send_json(req.body.clone()) {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(code)) => {
            return Err(format!("the provider returned HTTP {code}"));
        }
        Err(e) => return Err(format!("request failed: {e}")),
    };
    let v: serde_json::Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("bad reply from the provider: {e}"))?;
    parse_chat_reply(&s.provider, &v).ok_or_else(|| "the provider reply had no text".to_string())
}

/// Lightweight connectivity check per provider.
pub fn test_connection(s: &AiSettings) -> Result<String, String> {
    let ep = resolve_endpoint(s);
    let key = s.api_key.clone().unwrap_or_default();
    let call = match s.provider.as_str() {
        "anthropic" => {
            if key.is_empty() {
                return Err("save an Anthropic API key first".into());
            }
            ureq::get(format!("{ep}/models"))
                .header("x-api-key", key.as_str())
                .header("anthropic-version", "2023-06-01")
        }
        "gemini" => {
            if key.is_empty() {
                return Err("save a Gemini API key first".into());
            }
            ureq::get(format!("{ep}/models?key={key}"))
        }
        "ollama" => {
            // Works for local Ollama and Ollama Cloud / proxied instances.
            let mut c = ureq::get(format!("{ep}/api/tags"));
            if !key.is_empty() {
                c = c.header("Authorization", format!("Bearer {key}"));
            }
            return match c.call() {
                Ok(mut resp) => {
                    let model = resp
                        .body_mut()
                        .read_json::<serde_json::Value>()
                        .ok()
                        .and_then(|v| {
                            v.get("models")?
                                .as_array()?
                                .first()?
                                .get("name")?
                                .as_str()
                                .map(|s| s.to_string())
                        })
                        .unwrap_or_else(|| "no model listed".into());
                    Ok(format!("Ollama reachable (model: {model})"))
                }
                Err(ureq::Error::StatusCode(code)) => {
                    Err(format!("Ollama endpoint returned HTTP {code}"))
                }
                Err(e) => Err(format!("Ollama connection failed: {e}")),
            };
        }
        _ => {
            if key.is_empty() && !is_local_provider(&s.provider) {
                return Err(format!("save a {} API key first", s.provider));
            }
            let mut c = ureq::get(format!("{ep}/models"));
            if !key.is_empty() {
                c = c.header("Authorization", format!("Bearer {key}"));
            }
            c
        }
    };
    match call.call() {
        Ok(_) => Ok(format!("{} reachable", s.provider)),
        Err(ureq::Error::StatusCode(code)) => Err(format!("the provider returned HTTP {code}")),
        Err(e) => Err(format!("connection failed: {e}")),
    }
}

/// Polish titles through the configured provider (falls back to input on any error shape mismatch).
pub fn polish_titles_with(s: &AiSettings, titles: &[String]) -> Result<Vec<String>, String> {
    let prompt = format!(
        "Rewrite each of these video chapter titles to be short and clear (max 8 words). \
         Reply with ONLY the rewritten titles, one per line, same order and count. No numbering.\n\n{}",
        titles.join("\n")
    );
    let text = chat_text(s, &prompt)?;
    let lines: Vec<String> = text
        .lines()
        .map(|l| l.trim().trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ')').trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() == titles.len() {
        Ok(lines)
    } else {
        Ok(titles.to_vec())
    }
}

/// Cloud transcription via an OpenAI-compatible `/audio/transcriptions` endpoint.
/// Returns SRT text. Requires an API key (except local custom endpoints).
pub fn transcribe_cloud(s: &AiSettings, wav: &Path) -> Result<String, String> {
    if matches!(s.provider.as_str(), "anthropic" | "gemini" | "ollama") {
        return Err(format!(
            "cloud transcription needs an OpenAI-compatible provider (current: {}). Local whisper-cli works with any setup.",
            s.provider
        ));
    }
    let ep = resolve_endpoint(s);
    if ep.is_empty() {
        return Err("no endpoint configured".into());
    }
    let key = s.api_key.clone().unwrap_or_default();
    if key.is_empty() && !is_local_provider(&s.provider) {
        return Err("save an API key for this provider first (Settings)".into());
    }
    let data = std::fs::read(wav).map_err(|e| format!("could not read {}: {e}", wav.display()))?;
    let model = if s.model.trim().is_empty() {
        "whisper-1".to_string()
    } else {
        s.model.trim().to_string()
    };
    let boundary = "----SnagCraftBoundary7f3a";
    let mut body: Vec<u8> = Vec::new();
    let push_field = |body: &mut Vec<u8>, name: &str, value: &str| {
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
    };
    push_field(&mut body, "model", &model);
    push_field(&mut body, "response_format", "srt");
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(&data);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let mut call = ureq::post(format!("{ep}/audio/transcriptions"))
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"));
    if !key.is_empty() {
        call = call.header("Authorization", format!("Bearer {key}"));
    }
    let mut resp = match call.send(body) {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(code)) => {
            return Err(format!("transcription failed (HTTP {code})"));
        }
        Err(e) => return Err(format!("transcription request failed: {e}")),
    };
    resp.body_mut()
        .read_to_string()
        .map_err(|e| format!("bad transcription reply: {e}"))
}

// ------------------------------------------------------------------- Ollama

fn http_request(method: &str, path: &str, body: Option<&str>) -> Result<String, String> {
    let mut stream = TcpStream::connect("127.0.0.1:11434")
        .map_err(|_| "Ollama is not reachable on this PC (localhost:11434).".to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(120)))
        .ok();
    let body = body.unwrap_or("");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, body_text) = text
        .split_once("\r\n\r\n")
        .ok_or("bad response from Ollama")?;
    if !head.contains(" 200") {
        return Err(format!("Ollama answered: {}", first_line(head)));
    }
    Ok(dechunk(body_text, head))
}

fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or(s)
}

fn dechunk(body: &str, head: &str) -> String {
    if !head.to_ascii_lowercase().contains("chunked") {
        return body.to_string();
    }
    let mut out = String::new();
    let mut rest = body;
    loop {
        let Some(nl) = rest.find("\r\n") else { break };
        let Ok(size) = usize::from_str_radix(rest[..nl].trim(), 16) else {
            break;
        };
        if size == 0 {
            break;
        }
        let start = nl + 2;
        let end = (start + size).min(rest.len());
        out.push_str(&rest[start..end]);
        let skip = (end + 2).min(rest.len());
        rest = &rest[skip..];
    }
    out
}

/// First available Ollama model name, if any.
pub fn ollama_model() -> Option<String> {
    let body = http_request("GET", "/api/tags", None).ok()?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    v.get("models")?
        .as_array()?
        .first()?
        .get("name")?
        .as_str()
        .map(|s| s.to_string())
}

// ------------------------------------------------------------------ Whisper

fn find_whisper_bin() -> Option<String> {
    for name in ["whisper-cli", "whisper-cpp", "whisper", "main"] {
        let found = std::process::Command::new(name)
            .arg("--help")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success() || s.code() == Some(2))
            .unwrap_or(false);
        if found {
            return Some(name.to_string());
        }
    }
    None
}

fn find_whisper_model() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("SNAGCRAFT_WHISPER_MODEL") {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }
    let dir = crate::config::config_dir().join("models");
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "bin") {
                return Some(p);
            }
        }
    }
    None
}

/// Transcribe a WAV to an `.srt` file next to it using whisper-cli.
pub fn transcribe(wav: &Path) -> Result<PathBuf, String> {
    let bin = find_whisper_bin().ok_or(
        "whisper-cli was not found on PATH. Install whisper.cpp (https://github.com/ggml-org/whisper.cpp) \
         to enable free local captions.",
    )?;
    let model = find_whisper_model().ok_or(
        "No whisper model found. Download a ggml model (e.g. ggml-base.en.bin, ~140 MB) into \
         %LOCALAPPDATA%\\SnagCraft\\models or set SNAGCRAFT_WHISPER_MODEL.",
    )?;
    let out_prefix = wav.with_extension("");
    let status = std::process::Command::new(&bin)
        .args(["-m"])
        .arg(&model)
        .args(["-f"])
        .arg(wav)
        .args(["-osrt", "-of"])
        .arg(&out_prefix)
        .stdout(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("whisper failed to run: {e}"))?;
    if !status.success() {
        return Err("whisper exited with an error".into());
    }
    let srt = out_prefix.with_extension("srt");
    if srt.exists() {
        Ok(srt)
    } else {
        Err("whisper produced no caption file".into())
    }
}

// ----------------------------------------------------------------- chapters

/// Offline chapter titles: first meaningful OCR line per page (or the page title).
pub fn chapter_titles(pages: &[(String, String)]) -> Vec<String> {
    pages
        .iter()
        .map(|(title, text)| {
            text.lines()
                .map(|l| l.trim())
                .find(|l| l.chars().filter(|c| c.is_alphanumeric()).count() >= 3)
                .map(|l| l.chars().take(64).collect::<String>())
                .unwrap_or_else(|| title.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dechunks_response() {
        let body = "5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        assert_eq!(dechunk(body, "transfer-encoding: chunked"), "hello world");
        assert_eq!(dechunk("plain", "content-length: 5"), "plain");
    }

    #[test]
    fn builds_provider_requests() {
        let openai = AiSettings {
            provider: "openai".into(),
            model: String::new(),
            endpoint: String::new(),
            api_key: Some("sk-test".into()),
        };
        let r = build_chat_request(&openai, "hi").unwrap();
        assert_eq!(r.url, "https://api.openai.com/v1/chat/completions");
        assert!(r.headers.iter().any(|(k, v)| k == "Authorization" && v == "Bearer sk-test"));
        assert_eq!(r.body["model"], "gpt-4o-mini");

        let anthropic = AiSettings {
            provider: "anthropic".into(),
            model: "claude-x".into(),
            endpoint: String::new(),
            api_key: Some("ak".into()),
        };
        let r = build_chat_request(&anthropic, "hi").unwrap();
        assert_eq!(r.url, "https://api.anthropic.com/v1/messages");
        assert!(r.headers.iter().any(|(k, _)| k == "x-api-key"));

        let gemini = AiSettings {
            provider: "gemini".into(),
            model: String::new(),
            endpoint: String::new(),
            api_key: Some("gk".into()),
        };
        let r = build_chat_request(&gemini, "hi").unwrap();
        assert!(r.url.contains("gemini-2.0-flash:generateContent"));
        assert!(r.url.contains("key=gk"));

        let no_key = AiSettings { provider: "openai".into(), model: String::new(), endpoint: String::new(), api_key: None };
        assert!(build_chat_request(&no_key, "hi").is_err());

        // Ollama with a key (cloud/proxied): Bearer header is sent.
        let ollama_keyed = AiSettings {
            provider: "ollama".into(),
            model: "llama3.2".into(),
            endpoint: "https://ollama.com".into(),
            api_key: Some("tok".into()),
        };
        let r = build_chat_request(&ollama_keyed, "hi").unwrap();
        assert_eq!(r.url, "https://ollama.com/api/generate");
        assert!(r.headers.iter().any(|(k, v)| k == "Authorization" && v == "Bearer tok"));

        // LM Studio (local): no key required, default local endpoint.
        let lm = AiSettings {
            provider: "lmstudio".into(),
            model: String::new(),
            endpoint: String::new(),
            api_key: None,
        };
        let r = build_chat_request(&lm, "hi").unwrap();
        assert_eq!(r.url, "http://localhost:1234/v1/chat/completions");
        assert!(!r.headers.iter().any(|(k, _)| k == "Authorization"));

        // Abacus RouteLLM: Bearer key required, route-llm default model.
        let abacus = AiSettings {
            provider: "abacus".into(),
            model: String::new(),
            endpoint: String::new(),
            api_key: Some("abacus-key".into()),
        };
        let r = build_chat_request(&abacus, "hi").unwrap();
        assert_eq!(r.url, "https://routellm.abacus.ai/v1/chat/completions");
        assert_eq!(r.body["model"], "route-llm");
        assert!(r.headers.iter().any(|(k, v)| k == "Authorization" && v == "Bearer abacus-key"));
        let abacus_no_key = AiSettings { api_key: None, ..abacus.clone() };
        assert!(build_chat_request(&abacus_no_key, "hi").is_err());
    }

    #[test]
    fn chapter_titles_fall_back_to_page_title() {
        let pages = vec![
            ("Step 1".to_string(), "\n  Hello world this is a chart \nmore".to_string()),
            ("Invoice".to_string(), "   \n".to_string()),
        ];
        let titles = chapter_titles(&pages);
        assert_eq!(titles[0], "Hello world this is a chart");
        assert_eq!(titles[1], "Invoice");
    }
}
