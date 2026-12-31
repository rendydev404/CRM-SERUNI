//! Klien API v1 mesin ChatGerCep Seruni: membaca percakapan nomor resmi, membalas sebagai admin, dan menjeda AI per chat.
use crate::{config::ChatGercep, error::AppError};
use reqwest::Method;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct Rejected {
    pub code: String,
    pub text: String,
}
impl From<Rejected> for AppError {
    fn from(e: Rejected) -> Self {
        AppError::Bad(e.text)
    }
}
impl Rejected {
    fn new(code: &str, message: Option<&str>) -> Self {
        let text = match code {
            "network" => "ChatGerCep tidak menjawab. Coba lagi sebentar.".into(),
            "key_tidak_sah" => "Kunci ChatGerCep di server ini ditolak. Ganti dengan kunci yang masih berlaku.".into(),
            "fitur_tidak_dibuka" => "Fitur Riwayat percakapan belum dibuka untuk Seruni di ChatGerCep.".into(),
            _ => match message {
                Some(m) => format!("ChatGerCep: {}", m.chars().take(300).collect::<String>()),
                None => "ChatGerCep sedang bermasalah. Coba lagi sebentar.".into(),
            },
        };
        Self { code: code.into(), text }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Count {
    pub masuk: i32,
    pub ai: i32,
    pub manusia: i32,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub telepon: Option<String>,
    pub nama: Option<String>,
    pub cuplikan: Option<String>,
    pub pengirim_akhir: String,
    pub jumlah: Count,
    pub terakhir_pada: i64,
    pub bot: String,
    #[serde(default)]
    pub jeda_sampai: i64,
    /// null = nomornya tidak tersimpan sebagai kontak.
    #[serde(default)]
    pub kontak: Option<Saved>,
    #[serde(default)]
    pub kontak_diam: bool,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Saved {
    pub nama: Option<String>,
    pub aturan: String,
}
#[derive(Debug, Deserialize)]
pub struct Contact {
    pub telepon: String,
    pub nama: Option<String>,
    /// umum, balas, atau diam. Kosong untuk saran.
    #[serde(default)]
    pub aturan: String,
}
#[derive(Debug, Deserialize)]
pub struct Rules {
    pub umum: i64,
    pub balas: i64,
    pub diam: i64,
}
#[derive(Debug, Deserialize)]
pub struct Source {
    pub label: String,
}
#[derive(Debug, Deserialize)]
pub struct Contacts {
    pub abaikan_kontak: bool,
    pub jumlah: Rules,
    pub data: Vec<Contact>,
    pub berikutnya: Option<i64>,
    pub saran: Vec<Contact>,
    pub hp: Option<Source>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Message {
    pub id: String,
    pub peran: String,
    pub teks: String,
    pub waktu: i64,
}
#[derive(Debug, Deserialize)]
pub struct Page {
    pub data: Vec<Conversation>,
    pub berikutnya: Option<String>,
}
#[derive(Debug, Deserialize)]
pub struct Messages {
    pub data: Vec<Message>,
    pub ada_sebelumnya: bool,
}

async fn call<T: DeserializeOwned>(http: &reqwest::Client, cg: &ChatGercep, method: Method, path: &str, body: Option<Value>) -> Result<T, Rejected> {
    call_for(http, cg, method, path, body, Duration::from_secs(10)).await
}
async fn call_for<T: DeserializeOwned>(http: &reqwest::Client, cg: &ChatGercep, method: Method, path: &str, body: Option<Value>, limit: Duration) -> Result<T, Rejected> {
    let mut r = http.request(method, format!("{}/api/v1{path}", cg.base)).bearer_auth(&cg.key).timeout(limit);
    if let Some(b) = body {
        r = r.json(&b);
    }
    let lost = |_| Rejected::new("network", None);
    let res = r.send().await.map_err(lost)?;
    let ok = res.status().is_success();
    let bytes = res.bytes().await.map_err(lost)?;
    if ok {
        return serde_json::from_slice(&bytes).map_err(|_| Rejected::new("shape", Some("jawabannya tidak dikenali.")));
    }
    let j: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Err(Rejected::new(j["galat"]["kode"].as_str().unwrap_or("http"), j["galat"]["pesan"].as_str()))
}

pub async fn conversations(http: &reqwest::Client, cg: &ChatGercep, after: Option<&str>) -> Result<Page, Rejected> {
    let next = after.map(|c| format!("&setelah={c}")).unwrap_or_default();
    call(http, cg, Method::GET, &format!("/nomor/{}/percakapan?batas=50{next}", cg.number), None).await
}
/// 100 pesan terbaru sebelum `before`, lama ke baru.
pub async fn messages(http: &reqwest::Client, cg: &ChatGercep, conversation: i64, before: Option<i64>) -> Result<Messages, Rejected> {
    let older = before.map(|b| format!("&sebelum={b}")).unwrap_or_default();
    call(http, cg, Method::GET, &format!("/nomor/{}/percakapan/{conversation}/pesan?batas=100{older}", cg.number), None).await
}
/// Balas sebagai admin dari nomor resmi. ChatGerCep menjeda AI di chat itu. Hasilnya id antrean.
pub async fn reply(http: &reqwest::Client, cg: &ChatGercep, conversation: i64, text: &str) -> Result<String, Rejected> {
    let j: Value = call(http, cg, Method::POST, &format!("/nomor/{}/percakapan/{conversation}/balas", cg.number), Some(json!({"teks": text}))).await?;
    j["id"].as_str().map(String::from).ok_or_else(|| Rejected::new("shape", Some("jawabannya tidak dikenali.")))
}
/// (status, alasan): antre, terkirim, dibaca, atau gagal.
pub async fn delivery(http: &reqwest::Client, cg: &ChatGercep, id: &str) -> Result<(String, Option<String>), Rejected> {
    let j: Value = call(http, cg, Method::GET, &format!("/pesan/{id}"), None).await?;
    Ok((j["status"].as_str().unwrap_or("antre").to_string(), j["alasan"].as_str().map(String::from)))
}
pub async fn set_ai(http: &reqwest::Client, cg: &ChatGercep, conversation: i64, on: bool, minutes: i32) -> Result<Conversation, Rejected> {
    let body = if on { json!({"bot": "lanjut", "layani_lagi": true}) } else { json!({"bot": "jeda", "menit": minutes}) };
    call(http, cg, Method::PATCH, &format!("/nomor/{}/percakapan/{conversation}", cg.number), Some(body)).await
}

/// Sakelar utama nomor ini: AI membalas chat yang masuk. Saat mati, pesan tetap dicatat dan admin tetap bisa membalas.
pub async fn bot(http: &reqwest::Client, cg: &ChatGercep) -> Result<bool, Rejected> {
    let j: Value = call(http, cg, Method::GET, &format!("/nomor/{}", cg.number), None).await?;
    j["bot_aktif"].as_bool().ok_or_else(|| Rejected::new("shape", Some("jawabannya tidak dikenali.")))
}
pub async fn set_bot(http: &reqwest::Client, cg: &ChatGercep, on: bool) -> Result<(), Rejected> {
    call::<Value>(http, cg, Method::PATCH, &format!("/nomor/{}", cg.number), Some(json!({"bot_aktif": on}))).await.map(|_| ())
}

/// Id dokumen pengetahuan yang ada di nomor ini.
pub async fn documents(http: &reqwest::Client, cg: &ChatGercep) -> Result<Vec<String>, Rejected> {
    let j: Value = call(http, cg, Method::GET, &format!("/nomor/{}/knowledge", cg.number), None).await?;
    Ok(j["data"].as_array().into_iter().flatten().filter_map(|d| d["id"].as_str().map(String::from)).collect())
}
/// Hasilnya id dokumennya.
pub async fn add_document(http: &reqwest::Client, cg: &ChatGercep, title: &str, text: &str) -> Result<String, Rejected> {
    let title: String = title.chars().take(120).collect();
    let j: Value = call(http, cg, Method::POST, &format!("/nomor/{}/knowledge", cg.number), Some(json!({"judul": title, "teks": text}))).await?;
    j["id"].as_str().map(String::from).ok_or_else(|| Rejected::new("shape", Some("jawabannya tidak dikenali.")))
}
/// Yang sudah tidak ada dianggap terhapus.
pub async fn delete_document(http: &reqwest::Client, cg: &ChatGercep, id: &str) -> Result<(), Rejected> {
    match call::<Value>(http, cg, Method::DELETE, &format!("/nomor/{}/knowledge/{id}", cg.number), None).await {
        Err(e) if e.code != "tidak_ditemukan" => Err(e),
        _ => Ok(()),
    }
}
/// Peran dan batas AI di nomor ini.
pub async fn set_instructions(http: &reqwest::Client, cg: &ChatGercep, text: &str) -> Result<(), Rejected> {
    call::<Value>(http, cg, Method::PATCH, &format!("/nomor/{}/bot", cg.number), Some(json!({"instruksi": text, "belajar": true}))).await.map(|_| ())
}
/// Jumlah jawaban admin yang sudah dipelajari AI dari chat di nomor ini.
pub async fn learned(http: &reqwest::Client, cg: &ChatGercep) -> Result<i64, Rejected> {
    let j: Value = call(http, cg, Method::GET, &format!("/nomor/{}/pelajaran", cg.number), None).await?;
    Ok(j["total"].as_i64().unwrap_or_default())
}
/// Jawaban AI untuk satu pertanyaan, lewat jalur yang sama dengan chat sungguhan. Tidak ada yang terkirim.
pub async fn ask(http: &reqwest::Client, cg: &ChatGercep, question: &str, session: &str) -> Result<(String, i64), Rejected> {
    let body = json!({"nomor_id": cg.number, "pertanyaan": question, "id_sesi": session});
    let j: Value = call_for(http, cg, Method::POST, "/ai/jawab", Some(body), Duration::from_secs(90)).await?;
    Ok((j["jawaban"].as_str().unwrap_or_default().to_string(), j["ms"].as_i64().unwrap_or_default()))
}

pub async fn contacts(http: &reqwest::Client, cg: &ChatGercep, find: &str, rule: &str, from: i64, count: i64) -> Result<Contacts, Rejected> {
    let find = reqwest::Url::parse_with_params("http://x", [("cari", find)]).ok().and_then(|u| u.query().map(String::from)).unwrap_or_default();
    call(http, cg, Method::GET, &format!("/nomor/{}/kontak?{find}&aturan={rule}&mulai={from}&batas={count}", cg.number), None).await
}
/// (nomor, nama, aturan). Nama kosong dan aturan null = yang lama dipertahankan.
pub async fn save_contacts<'a>(http: &reqwest::Client, cg: &ChatGercep, rows: impl Iterator<Item = (&'a str, &'a str, Option<&'a str>)>) -> Result<i64, Rejected> {
    let data: Vec<Value> = rows.map(|(phone, name, rule)| {
        let mut r = json!({"telepon": phone, "nama": name});
        if let Some(rule) = rule {
            r["aturan"] = json!(rule);
        }
        r
    }).collect();
    let j: Value = call(http, cg, Method::PUT, &format!("/nomor/{}/kontak", cg.number), Some(json!({"data": data}))).await?;
    Ok(j["disimpan"].as_i64().unwrap_or_default())
}
pub async fn delete_contacts(http: &reqwest::Client, cg: &ChatGercep, phones: &[String]) -> Result<(), Rejected> {
    call::<Value>(http, cg, Method::DELETE, &format!("/nomor/{}/kontak", cg.number), Some(json!({"telepon": phones}))).await.map(|_| ())
}
/// Sakelar umum: AI tidak membalas kontak tersimpan.
pub async fn set_contacts_silent(http: &reqwest::Client, cg: &ChatGercep, silent: bool) -> Result<(), Rejected> {
    call::<Value>(http, cg, Method::PATCH, &format!("/nomor/{}/kontak", cg.number), Some(json!({"abaikan_kontak": silent}))).await.map(|_| ())
}
/// Salin kontak dari HP nomor yang pengetahuannya dipakai nomor resmi ini. Hasilnya jumlah kontak.
pub async fn pull_contacts(http: &reqwest::Client, cg: &ChatGercep) -> Result<i64, Rejected> {
    let j: Value = call(http, cg, Method::POST, &format!("/nomor/{}/kontak/ambil", cg.number), None).await?;
    Ok(j["jumlah"].as_i64().unwrap_or_default())
}
