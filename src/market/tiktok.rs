//! TikTok Shop Partner API (202309): layanan pelanggan. Bekerja begitu izin "Customer Service" disetujui dan tokonya disambungkan ulang di ERP.
use super::{card, Conversation, From, Message, Problem, Shop, id};
use crate::config::TiktokApp;
use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::Method;
use serde_json::{Value, json};
use std::{collections::BTreeMap, time::Duration};

#[derive(Clone, Copy)]
pub struct Tiktok<'a> {
    pub http: &'a reqwest::Client,
    pub app: &'a TiktokApp,
    pub shop: &'a Shop,
}

impl Tiktok<'_> {
    async fn call(&self, method: Method, path: &str, query: &[(&str, String)], body: Option<&Value>) -> Result<Value, Problem> {
        let token = self.shop.token()?;
        let mut q: BTreeMap<&str, String> = query.iter().cloned().collect();
        q.extend([("app_key", self.app.key.clone()), ("timestamp", Utc::now().timestamp().to_string()), ("shop_cipher", self.shop.cipher.clone())]);
        // Yang ditandatangani harus persis sama dengan yang dikirim.
        let body = body.map(Value::to_string).unwrap_or_default();
        let joined: String = q.iter().map(|(k, v)| format!("{k}{v}")).collect();
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(self.app.secret.as_bytes()).expect("kunci HMAC");
        mac.update(format!("{0}{path}{joined}{body}{0}", self.app.secret).as_bytes());
        q.insert("sign", hex::encode(mac.finalize().into_bytes()));
        let mut r = self.http.request(method, format!("{}{path}", self.app.base)).timeout(Duration::from_secs(20)).query(&q).header("x-tts-access-token", token).header("content-type", "application/json");
        if !body.is_empty() {
            r = r.body(body);
        }
        let bytes = r.send().await.map_err(|_| Problem::Other("TikTok tidak menjawab.".into()))?.bytes().await.map_err(|_| Problem::Other("Jawaban TikTok terputus.".into()))?;
        let mut j: Value = serde_json::from_slice(&bytes).map_err(|_| Problem::Other("Jawaban TikTok tidak dikenali.".into()))?;
        match j["code"].as_i64() {
            Some(0) => Ok(j["data"].take()),
            Some(105005) => Err(Problem::NoPermission),
            Some(105000..=105004) => Err(Problem::Expired),
            _ => Err(Problem::Other(format!("TikTok: {}", j["message"].as_str().unwrap_or("ditolak tanpa keterangan").replace(token, "").chars().take(200).collect::<String>()))),
        }
    }

    pub async fn conversations(&self, after: Option<&str>) -> Result<(Vec<Conversation>, Option<String>), Problem> {
        let mut q = vec![("page_size", "20".to_string())];
        q.extend(after.map(|a| ("page_token", a.to_string())));
        let j = self.call(Method::GET, "/customer_service/202309/conversations", &q, None).await?;
        let rows = j["conversations"].as_array().into_iter().flatten().filter_map(|c| {
            let buyer = c["participants"].as_array()?.iter().find(|p| p["role"] == "BUYER")?;
            let last = &c["latest_message"];
            Some(Conversation { id: id(&c["id"]), buyer_id: id(&buyer["im_user_id"]), user_id: id(&buyer["user_id"]), name: buyer["nickname"].as_str().unwrap_or_default().into(), last_id: id(&last["id"]), last_at: DateTime::from_timestamp(last["create_time"].as_i64()?, 0)? })
        }).filter(|c| !c.id.is_empty()).collect();
        Ok((rows, j["next_page_token"].as_str().filter(|t| !t.is_empty()).map(String::from)))
    }

    /// TikTok memberi paling banyak 10 pesan sekali minta, dan banyak yang hanya pemberitahuan. `deep`: percakapan yang belum dikenal diambil sampai 40.
    pub async fn messages(&self, c: &Conversation, deep: bool) -> Result<Vec<Message>, Problem> {
        let (mut out, mut token): (Vec<Message>, Option<String>) = (vec![], None);
        for _ in 0..if deep { 4 } else { 1 } {
            let mut q = vec![("page_size", "10".to_string()), ("sort_order", "DESC".into()), ("sort_field", "create_time".into())];
            q.extend(token.take().map(|t| ("page_token", t)));
            let j = self.call(Method::GET, &format!("/customer_service/202309/conversations/{}/messages", c.id), &q, None).await?;
            out.extend(j["messages"].as_array().into_iter().flatten().filter_map(read));
            token = j["next_page_token"].as_str().filter(|t| !t.is_empty()).map(String::from);
            if token.is_none() {
                break;
            }
        }
        out.sort_by_key(|m| m.at);
        Ok(out)
    }

    /// (nomor pesanan, `user_id` pembelinya), paling banyak 50 nomor dipisah koma. Yang bukan milik toko ini tidak ikut di jawabannya.
    pub async fn buyers(&self, orders: &str) -> Result<Vec<(String, String)>, Problem> {
        let j = self.call(Method::GET, "/order/202309/orders", &[("ids", orders.to_string())], None).await?;
        Ok(j["orders"].as_array().into_iter().flatten().map(|o| (id(&o["id"]), id(&o["user_id"]))).filter(|o| !o.1.is_empty()).collect())
    }

    /// Foto utama satu produk, versi kecil. None: produknya tidak punya foto atau bukan milik toko ini.
    pub async fn image(&self, product: &str) -> Result<Option<String>, Problem> {
        let j = self.call(Method::GET, &format!("/product/202309/products/{product}"), &[], None).await?;
        let m = &j["main_images"][0];
        Ok(m["thumb_urls"][0].as_str().or(m["urls"][0].as_str()).filter(|u| u.starts_with("https://")).map(String::from))
    }

    pub async fn send(&self, conversation: &str, text: &str) -> Result<String, Problem> {
        let j = self.call(Method::POST, &format!("/customer_service/202309/conversations/{conversation}/messages"), &[], Some(&json!({"type": "TEXT", "content": json!({"content": text}).to_string()}))).await?;
        Some(id(&j["message_id"])).filter(|i| !i.is_empty()).ok_or_else(|| Problem::Other("TikTok tidak memberi nomor pesannya.".into()))
    }
}

fn read(m: &Value) -> Option<Message> {
    let kind = m["type"].as_str().unwrap_or("TEXT").to_lowercase();
    // Isi pesannya JSON di dalam teks.
    let content: Value = m["content"].as_str().and_then(|c| serde_json::from_str(c).ok()).unwrap_or(Value::Null);
    let (text, card) = if kind == "text" { (content["content"].as_str().unwrap_or_default().trim().to_string(), None) } else { card::tiktok(&kind, &content) };
    let media = card.as_ref().filter(|c| c.kind == "photo" && !c.url.is_empty()).map(|c| c.url.clone());
    let from = match m["sender"]["role"].as_str().unwrap_or_default() {
        "BUYER" => From::Buyer,
        // Ajakan dan pemberitahuan otomatis dikirim atas nama toko. Tulisan admin selalu punya jenis yang jelas.
        "SHOP" | "CUSTOMER_SERVICE" if kind == "other" || kind == "notification" => From::System,
        "SHOP" | "CUSTOMER_SERVICE" => From::Shop,
        _ => From::System,
    };
    Some(Message { id: id(&m["id"]), from, item_id: Some(id(&content["product_id"])).filter(|i| kind == "product_card" && !i.is_empty()), media, card, text, kind: if kind == "product_card" { "item".into() } else { kind }, at: DateTime::from_timestamp(m["create_time"].as_i64()?, 0)? }).filter(|m| !m.id.is_empty() && !m.text.is_empty())
}
