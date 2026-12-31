//! Chat pembeli di toko online: Shopee dan TikTok Shop. Tokennya milik ERP dan hanya dibaca di sini, tidak pernah diperbarui:
//! token lama hangus begitu diperpanjang, dan ERP bisa kehilangan sambungannya.
pub mod api;
pub mod brain;
pub mod buyers;
pub mod card;
pub mod guard;
pub mod shopee;
pub mod sync;
pub mod tiktok;
pub mod twin;
pub mod vision;

use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Utc};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Shop {
    pub id: i32,
    pub platform: String,
    pub name: String,
    pub external_id: String,
    pub cipher: String,
    pub app_slot: i32,
    pub access_token: String,
    pub token_expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Problem {
    /// Aplikasinya belum diberi izin chat oleh TikTok atau Shopee.
    #[error("Izin chat belum diberikan untuk toko ini.")]
    NoPermission,
    #[error("Token toko habis dan belum diperbarui ERP.")]
    Expired,
    #[error("{0}")]
    Other(String),
}

/// Percakapan di toko, terbaru dulu.
#[derive(Debug, Clone)]
pub struct Conversation {
    pub id: String,
    pub buyer_id: String,
    /// Akun pembeli yang sama dengan di pesanannya. Hanya TikTok; Shopee mengenali dari username.
    pub user_id: String,
    pub name: String,
    pub last_id: String,
    pub last_at: DateTime<Utc>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum From {
    Buyer,
    /// Balasan otomatis bawaan aplikasinya. Pembeli tetap dianggap belum dijawab.
    System,
    Shop,
}
#[derive(Debug, Clone)]
pub struct Message {
    pub id: String,
    pub from: From,
    pub kind: String,
    pub text: String,
    pub item_id: Option<String>,
    /// Alamat foto.
    pub media: Option<String>,
    /// Isi pesan khusus.
    pub card: Option<card::ShopCard>,
    pub at: DateTime<Utc>,
}

/// Token toko di ERP: "enc:" + base64(iv 12 byte, tag 16 byte, isi), AES-256-GCM dengan kunci sha256(APP_KEY).
pub fn decrypt(app_key: &str, stored: &str) -> Option<String> {
    let Some(body) = stored.strip_prefix("enc:") else { return Some(stored.to_string()) };
    let raw = STANDARD.decode(body).ok().filter(|r| r.len() > 28)?;
    let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &Sha256::digest(app_key)).ok()?);
    let nonce = Nonce::try_assume_unique_for_key(&raw[..12]).ok()?;
    // Pustaka ini menaruh tag di belakang isinya.
    let mut data = [&raw[28..], &raw[12..28]].concat();
    let plain = key.open_in_place(nonce, Aad::empty(), &mut data).ok()?;
    String::from_utf8(plain.to_vec()).ok()
}

/// Toko yang tersambung di ERP, lewat view `crm_toko` (deploy/erp-toko.sql).
pub async fn shops(erp: &PgPool, app_key: &str) -> sqlx::Result<Vec<Shop>> {
    let mut list: Vec<Shop> = sqlx::query_as("select id, platform, name, external_id, cipher, app_slot, access_token, token_expires_at from crm_toko order by id").fetch_all(erp).await?;
    for s in &mut list {
        s.access_token = decrypt(app_key, &s.access_token).unwrap_or_default();
    }
    Ok(list)
}
impl Shop {
    /// Token yang masih berlaku sedikitnya semenit lagi.
    pub fn token(&self) -> Result<&str, Problem> {
        if self.access_token.is_empty() || self.token_expires_at < Utc::now().timestamp() + 60 { Err(Problem::Expired) } else { Ok(&self.access_token) }
    }
}

/// Id di jawaban toko kadang angka, kadang teks.
pub(crate) fn id(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::aead::NONCE_LEN;
    #[test]
    fn token_erp_terbaca() {
        // Dibuat dengan susunan yang sama seperti encrypt() di ERP: iv, tag, isi.
        let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &Sha256::digest("kunci-aplikasi-erp")).unwrap());
        let mut data = b"token-toko".to_vec();
        let tag = key.seal_in_place_separate_tag(Nonce::assume_unique_for_key([7; NONCE_LEN]), Aad::empty(), &mut data).unwrap();
        let stored = format!("enc:{}", STANDARD.encode([&[7u8; NONCE_LEN][..], tag.as_ref(), &data].concat()));
        assert_eq!(decrypt("kunci-aplikasi-erp", &stored).as_deref(), Some("token-toko"));
        assert_eq!(decrypt("kunci-lain-yang-salah", &stored), None);
        assert_eq!(decrypt("x", "polos").as_deref(), Some("polos"));
    }
}
