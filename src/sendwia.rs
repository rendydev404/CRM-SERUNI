//! Klien API v2 SendWia, penyedia nomor WhatsApp resmi (Meta) milik Seruni.
use crate::{config::SendWia, error::AppError};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

/// Batas biaya satu pesan (Rp). SendWia menolak mengirim bila harganya lebih dari ini.
const MAX_CHARGE: i64 = 1_500;

#[derive(Debug, Clone, PartialEq)]
pub struct Rejected {
    /// 0 = tidak ada jawaban.
    pub status: u16,
    pub code: String,
    pub text: String,
}
impl From<Rejected> for AppError {
    fn from(e: Rejected) -> Self {
        AppError::Bad(e.text)
    }
}

fn explain(code: &str, message: Option<&str>) -> String {
    match code {
        "unauthorized" | "http_401" => "API key SendWia ditolak. Periksa atau buat key baru di SendWia.".into(),
        "insufficient_balance" => "Saldo SendWia tidak cukup. Isi saldo dulu di SendWia.".into(),
        "official_payment_missing" => "Nomor resmi ini belum memakai Sistem TopUp di SendWia.".into(),
        "device_disconnected" => "Nomor resmi terputus di SendWia. Hubungkan ulang di SendWia.".into(),
        "template_not_found" => "Template ini sudah tidak ada di SendWia.".into(),
        "template_pending" => "Template ini masih menunggu persetujuan Meta.".into(),
        "template_rejected" => "Template ini ditolak Meta.".into(),
        "recipient_unsubscribed" => "Customer ini sudah membalas STOP.".into(),
        "spend_limit_reached" => "Batas pengeluaran di SendWia tercapai.".into(),
        _ => match message {
            Some(m) => format!("SendWia: {}", m.chars().take(300).collect::<String>()),
            None => "SendWia menolak permintaan ini tanpa keterangan.".into(),
        },
    }
}

pub async fn call(http: &reqwest::Client, sw: &SendWia, method: Method, path: &str, body: Option<&Value>, key: Option<&str>) -> Result<Value, Rejected> {
    let mut r = http.request(method, format!("{}/api/v2{path}", sw.base)).bearer_auth(&sw.key).timeout(Duration::from_secs(20));
    if let Some(b) = body {
        r = r.json(b);
    }
    if let Some(k) = key {
        r = r.header("idempotency-key", k);
    }
    let lost = |_| Rejected { status: 0, code: "network".into(), text: "SendWia tidak menjawab. Coba lagi sebentar.".into() };
    let res = r.send().await.map_err(lost)?;
    let status = res.status().as_u16();
    let j: Value = serde_json::from_slice(&res.bytes().await.map_err(lost)?).unwrap_or(Value::Null);
    if status < 300 {
        return Ok(j);
    }
    let code = j["error"]["code"].as_str().map_or_else(|| format!("http_{status}"), String::from);
    Err(Rejected { status, text: explain(if status == 401 { "unauthorized" } else { &code }, j["error"]["message"].as_str()), code })
}

/// Cari nomor resmi (Meta) yang terhubung di akun SendWia ini dan pakai sebagai pengirim. Nomor tidak resmi tidak pernah dipilih.
/// Nomor yang diisi di pengaturan server tidak diganti.
pub async fn find(http: &reqwest::Client, sw: &SendWia) -> Result<String, Rejected> {
    if let (true, Some(id)) = (sw.account.fixed, sw.account.get()) {
        return Ok(id);
    }
    let j = call(http, sw, Method::GET, "/accounts", None, None).await?;
    let list: Vec<&Value> = j["data"].as_array().into_iter().flatten().filter(|a| a["gateway"] == "official").collect();
    // Nomor yang sedang dipakai tidak berpindah selama masih terdaftar, walau sedang terputus atau ada nomor resmi lain.
    let now = sw.account.get().filter(|id| list.is_empty() || list.iter().any(|a| a["id"] == id.as_str()));
    let ids: Vec<&str> = list.iter().filter(|a| a["status"] == "connected").filter_map(|a| a["id"].as_str()).collect();
    match (ids.as_slice(), now) {
        (_, Some(now)) => Ok(now),
        ([id], None) => {
            sw.account.set(id);
            Ok(id.to_string())
        }
        ([], None) => Err(Rejected { status: 0, code: "no_number".into(), text: "Nomor WhatsApp resmi belum dihubungkan di SendWia.".into() }),
        (_, None) => Err(Rejected { status: 0, code: "many_numbers".into(), text: "Ada lebih dari satu nomor resmi di SendWia. Isi SENDWIA_ACCOUNT di server dengan nomor yang dipakai.".into() }),
    }
}
/// Nomor pengirim yang sudah dikenal, atau dicari dulu.
pub async fn account(http: &reqwest::Client, sw: &SendWia) -> Result<String, Rejected> {
    match sw.account.get() {
        Some(id) => Ok(id),
        None => find(http, sw).await,
    }
}

#[derive(Debug, PartialEq)]
pub enum Sent {
    /// Diterima, dengan id pesannya.
    Ok(String),
    /// Pesan ini gagal. `recipient`: penyebabnya jelas nomor tujuannya, bukan pengaturan kita.
    Failed { text: String, recipient: bool },
    /// Belum pasti atau sedang terganggu. Aman diulang karena kuncinya sama.
    Later(String),
    /// Salah pengaturan (key, saldo, template, nomor): semua pesan berikutnya juga akan gagal, jadi berhenti dulu.
    Stop(String),
}

/// Kirim satu template. `key` sama = pesan yang sama: SendWia tidak mengirimnya dua kali.
pub async fn send(http: &reqwest::Client, sw: &SendWia, template: i64, to: &str, vars: &[String], key: &str) -> Sent {
    let parameters: Vec<Value> = vars.iter().map(|v| json!({"type": "text", "text": v})).collect();
    let components = if vars.is_empty() { json!([]) } else { json!([{"type": "body", "parameters": parameters}]) };
    let from = match account(http, sw).await {
        Ok(id) => id,
        Err(e) if e.code == "network" => return Sent::Later(e.text),
        Err(e) => return Sent::Stop(e.text),
    };
    let body = json!({"from": from, "to": to, "type": "template", "template_id": template, "components": components, "max_charge_idr": MAX_CHARGE});
    match call(http, sw, Method::POST, "/messages", Some(&body), Some(key)).await {
        Ok(j) => match j["data"]["message_id"].as_str() {
            Some(id) => Sent::Ok(id.to_string()),
            None => Sent::Later("SendWia belum memberi nomor pesannya.".into()),
        },
        Err(e) => classify(e),
    }
}
fn classify(e: Rejected) -> Sent {
    let busy = e.code.contains("in_progress") || e.code.contains("in_flight") || e.code.starts_with("idempotency") && e.text.contains("masih diproses");
    match e.status {
        0 | 408 | 429 | 500.. => Sent::Later(e.text),
        _ if busy => Sent::Later(e.text),
        _ if e.code.starts_with("recipient") => Sent::Failed { text: e.text, recipient: true },
        401..=404 => Sent::Stop(e.text),
        _ => match e.code.as_str() {
            "insufficient_balance" | "official_payment_missing" | "device_disconnected" | "template_not_found" | "template_pending" | "template_rejected" | "spend_limit_reached" | "max_charge_exceeded" => Sent::Stop(e.text),
            _ => Sent::Failed { text: e.text, recipient: false },
        },
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Template {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub meta_name: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub rejection_reason: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub footer: Option<String>,
    #[serde(default)]
    pub header: Value,
    #[serde(default)]
    pub buttons: Value,
    #[serde(default)]
    pub variables: Option<Vec<Variable>>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Variable {
    #[serde(default)]
    pub example: Option<String>,
}

pub async fn templates(http: &reqwest::Client, sw: &SendWia) -> Result<Vec<Template>, Rejected> {
    let from = account(http, sw).await?;
    let j = call(http, sw, Method::GET, &format!("/templates?gateway=official&status=all&limit=100&from={from}"), None, None).await?;
    serde_json::from_value(j["data"]["data"].clone()).map_err(|_| Rejected { status: 0, code: "shape".into(), text: "Jawaban daftar template dari SendWia tidak dikenali.".into() })
}
/// `refresh`: SendWia menanyakan statusnya langsung ke Meta.
pub async fn template(http: &reqwest::Client, sw: &SendWia, id: i64) -> Result<Template, Rejected> {
    let j = call(http, sw, Method::GET, &format!("/templates/{id}?refresh=true"), None, None).await?;
    serde_json::from_value(j["data"].clone()).map_err(|_| Rejected { status: 0, code: "shape".into(), text: "Jawaban template dari SendWia tidak dikenali.".into() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arti_penolakan() {
        let r = |status, code: &str| classify(Rejected { status, code: code.into(), text: "x".into() });
        for (status, code) in [(0, "network"), (429, "rate_limited"), (502, "http_502"), (409, "request_in_progress")] {
            assert_eq!(r(status, code), Sent::Later("x".into()), "{code}");
        }
        for (status, code) in [(401, "unauthorized"), (422, "insufficient_balance"), (422, "template_pending"), (404, "template_not_found"), (409, "device_disconnected")] {
            assert_eq!(r(status, code), Sent::Stop("x".into()), "{code}");
        }
        assert_eq!(r(403, "recipient_unsubscribed"), Sent::Failed { text: "x".into(), recipient: true });
        assert_eq!(r(422, "lain"), Sent::Failed { text: "x".into(), recipient: false });
    }
}
