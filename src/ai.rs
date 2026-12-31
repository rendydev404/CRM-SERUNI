//! Klien AI yang kompatibel dengan OpenAI (9Router). Model dicoba berurutan: akun di balik 9Router kadang terkunci bergantian.
use crate::config::Ai;
use base64::Engine;
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct Answer {
    pub json: Value,
    pub model: String,
    pub tokens: i32,
}

/// Minta satu jawaban berbentuk JSON.
pub async fn ask(http: &reqwest::Client, ai: &Ai, system: &str, turns: &[(&str, String)]) -> Result<Answer, String> {
    let mut messages = vec![json!({"role": "system", "content": system})];
    messages.extend(turns.iter().map(|(role, text)| json!({"role": role, "content": text})));
    complete(http, ai, messages).await
}
/// Seperti `ask`, tentang satu gambar.
pub async fn ask_image(http: &reqwest::Client, ai: &Ai, system: &str, text: &str, mime: &str, image: &[u8]) -> Result<Answer, String> {
    let url = format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(image));
    complete(http, ai, vec![json!({"role": "system", "content": system}), json!({"role": "user", "content": [{"type": "text", "text": text}, {"type": "image_url", "image_url": {"url": url}}]})]).await
}
async fn complete(http: &reqwest::Client, ai: &Ai, messages: Vec<Value>) -> Result<Answer, String> {
    let mut why = "Model AI belum diatur.".to_string();
    for model in &ai.models {
        let body = json!({"model": model, "messages": messages, "temperature": 0.3, "max_tokens": 2500, "stream": false, "response_format": {"type": "json_object"}});
        let sent = http.post(format!("{}/chat/completions", ai.base)).bearer_auth(&ai.key).timeout(Duration::from_secs(60)).json(&body).send().await;
        let Ok(res) = sent else {
            why = "AI tidak menjawab.".into();
            continue;
        };
        let status = res.status().as_u16();
        let j: Value = match res.bytes().await { Ok(b) => serde_json::from_slice(&b).unwrap_or(Value::Null), Err(_) => Value::Null };
        if let Some(found) = j["choices"][0]["message"]["content"].as_str().and_then(object) {
            return Ok(Answer { json: found, model: model.clone(), tokens: j["usage"]["total_tokens"].as_i64().unwrap_or(0) as i32 });
        }
        why = if status == 401 { "Kunci 9Router ditolak.".into() } else { format!("{model} gagal menjawab (HTTP {status}).") };
    }
    Err(why)
}

/// Objek JSON di dalam jawaban, walau dibungkus ``` atau diberi kata pengantar.
fn object(text: &str) -> Option<Value> {
    let (from, to) = (text.find('{')?, text.rfind('}')?);
    serde_json::from_str::<Value>(text.get(from..=to)?).ok().filter(Value::is_object)
}

#[cfg(test)]
mod tests {
    #[test]
    fn json_terbungkus() {
        assert_eq!(super::object("Baik:\n```json\n{\"a\": 1}\n```").unwrap()["a"], 1);
        assert!(super::object("tanpa json").is_none());
    }
}
