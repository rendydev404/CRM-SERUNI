use std::sync::{Arc, RwLock};

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub bind: String,
    pub public_url: String,
    pub cookie_secure: bool,
    pub wa: Option<SendWia>,
    /// Rahasia webhook SendWia: memeriksa tanda tangan kabar status pesan.
    pub wa_webhook_secret: Option<String>,
    pub chat: Option<ChatGercep>,
    /// postgres://… akun baca-saja (deploy/erp-akses.sql) di database ERP. Kosong = data hanya dari impor berkas.
    pub erp_url: Option<String>,
    /// Kunci aplikasi toko online, sama dengan yang dipakai ERP. Kosong = tab Shopee dan TikTok belum tersambung.
    pub market: Option<Market>,
    pub ai: Option<Ai>,
}

#[derive(Clone)]
pub struct Market {
    /// APP_KEY milik ERP: membuka token toko yang disimpannya terenkripsi.
    pub erp_key: String,
    pub shopee: Option<ShopeeApp>,
    /// Aplikasi TikTok menurut slotnya di ERP (1 dan 2): token hanya sah untuk aplikasi penerbitnya.
    pub tiktok: Vec<(i32, TiktokApp)>,
}
#[derive(Clone)]
pub struct ShopeeApp {
    pub base: String,
    pub id: String,
    pub key: String,
}
#[derive(Clone)]
pub struct TiktokApp {
    pub base: String,
    pub key: String,
    pub secret: String,
}
/// 9Router atau layanan lain yang kompatibel dengan OpenAI.
#[derive(Clone)]
pub struct Ai {
    pub base: String,
    pub key: String,
    /// Yang di depan dicoba lebih dulu.
    pub models: Vec<String>,
}

/// Mesin ChatGerCep Seruni, yang AI-nya menjawab balasan di nomor resmi. Tanpa ini layar Chat kosong.
#[derive(Clone)]
pub struct ChatGercep {
    pub base: String,
    pub key: String,
    /// Id nomor resmi di ChatGerCep.
    pub number: String,
}

/// Nomor WhatsApp resmi (Meta) di SendWia, hanya untuk pesan pertama. Tanpa ini tidak ada pesan yang keluar.
#[derive(Clone)]
pub struct SendWia {
    pub base: String,
    pub key: String,
    pub account: Account,
    /// Antrean boleh mengirim ke pelanggan. Mati di komputer pengembang, supaya data contoh tidak pernah terkirim ke orang sungguhan.
    pub live: bool,
}

/// Id nomor pengirim di SendWia (acc_…). Tidak diisi di pengaturan = dicari sendiri begitu nomor resminya terhubung (`sendwia::find`).
#[derive(Clone)]
pub struct Account {
    id: Arc<RwLock<Option<String>>>,
    pub fixed: bool,
}
impl Account {
    pub fn new(id: Option<String>) -> Self {
        Self { fixed: id.is_some(), id: Arc::new(RwLock::new(id)) }
    }
    /// None = belum ada nomor resmi yang terhubung.
    pub fn get(&self) -> Option<String> {
        self.id.read().unwrap().clone()
    }
    pub fn set(&self, id: &str) {
        *self.id.write().unwrap() = Some(id.to_string());
    }
}

fn opt(key: &str) -> Option<String> {
    std::env::var(key).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Muat .env sederhana (KEY=VALUE) tanpa menimpa variabel yang sudah ada. Dipanggil sebelum runtime menyala.
pub fn load_dotenv() {
    let Ok(text) = std::fs::read_to_string(".env") else { return };
    for line in text.lines().filter(|l| !l.trim_start().starts_with('#')) {
        if let Some((k, v)) = line.split_once('=')
            && std::env::var(k.trim()).is_err()
        {
            // SAFETY: dipanggil di awal main, belum ada thread lain.
            unsafe { std::env::set_var(k.trim(), v.trim()) }
        }
    }
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let wa = opt("SENDWIA_API_KEY").map(|key| SendWia {
            base: opt("SENDWIA_API_URL").unwrap_or_else(|| "https://api.sendwia.com".into()).trim_end_matches('/').to_string(),
            key, account: Account::new(opt("SENDWIA_ACCOUNT")), live: opt("SENDWIA_KIRIM").as_deref() == Some("true"),
        });
        Ok(Self {
            database_url: opt("DATABASE_URL").ok_or_else(|| anyhow::anyhow!("DATABASE_URL belum diisi"))?,
            bind: opt("BIND").unwrap_or_else(|| "0.0.0.0:8791".into()),
            public_url: opt("PUBLIC_URL").unwrap_or_else(|| "http://localhost:8791".into()).trim_end_matches('/').to_string(),
            cookie_secure: opt("COOKIE_SECURE").as_deref() != Some("false"),
            wa,
            wa_webhook_secret: opt("SENDWIA_WEBHOOK_SECRET"),
            chat: match (opt("CHATGERCEP_URL"), opt("CHATGERCEP_KEY"), opt("CHATGERCEP_NOMOR")) {
                (Some(base), Some(key), Some(number)) => Some(ChatGercep { base: base.trim_end_matches('/').to_string(), key, number }),
                _ => None,
            },
            erp_url: opt("ERP_DATABASE_URL"),
            market: opt("ERP_APP_KEY").map(|erp_key| Market {
                erp_key,
                shopee: opt("SHOPEE_PARTNER_ID").zip(opt("SHOPEE_PARTNER_KEY")).map(|(id, key)| ShopeeApp { base: opt("SHOPEE_URL").unwrap_or_else(|| "https://partner.shopeemobile.com".into()), id, key }),
                tiktok: [(1, "TIKTOK_APP_KEY", "TIKTOK_APP_SECRET"), (2, "TIKTOK2_APP_KEY", "TIKTOK2_APP_SECRET")].into_iter()
                    .filter_map(|(slot, k, s)| Some((slot, TiktokApp { base: opt("TIKTOK_URL").unwrap_or_else(|| "https://open-api.tiktokglobalshop.com".into()), key: opt(k)?, secret: opt(s)? }))).collect(),
            }),
            ai: opt("AI_URL").zip(opt("AI_KEY")).map(|(base, key)| Ai {
                base: base.trim_end_matches('/').to_string(), key,
                models: opt("AI_MODEL").unwrap_or_else(|| "cx/gpt-5.6-luna,ag/gemini-4-hydrogen".into()).split(',').map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect(),
            }),
        })
    }

    pub fn for_test() -> Self {
        Self {
            database_url: String::new(),
            bind: String::new(),
            public_url: "http://localhost".into(),
            cookie_secure: false,
            wa: None,
            wa_webhook_secret: Some("rahasia-uji".into()),
            chat: None,
            erp_url: None,
            market: None,
            ai: None,
        }
    }
}
