//! Shopee Open Platform v2: chat dan produk.
use super::{card, Conversation, From, Message, Problem, Shop, id};
use crate::config::ShopeeApp;
use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::Method;
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct Shopee<'a> {
    pub http: &'a reqwest::Client,
    pub app: &'a ShopeeApp,
    pub shop: &'a Shop,
}
const SEND: &str = "/api/v2/sellerchat/send_message";

impl Shopee<'_> {
    async fn call(&self, method: Method, path: &str, query: &[(&str, String)], body: Option<&Value>) -> Result<Value, Problem> {
        let token = self.shop.token()?;
        let ts = Utc::now().timestamp();
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(self.app.key.as_bytes()).expect("kunci HMAC");
        mac.update(format!("{}{path}{ts}{token}{}", self.app.id, self.shop.external_id).as_bytes());
        let sign = hex::encode(mac.finalize().into_bytes());
        let mut r = self.http.request(method, format!("{}{path}", self.app.base)).timeout(Duration::from_secs(20))
            .query(&[("partner_id", self.app.id.as_str()), ("timestamp", &ts.to_string()), ("access_token", token), ("shop_id", &self.shop.external_id), ("sign", &sign)]).query(query);
        if let Some(b) = body {
            r = r.json(b);
        }
        // Alamat permintaan memuat token, jadi pesan galat bawaan tidak pernah diteruskan.
        let bytes = r.send().await.map_err(|_| Problem::Other("Shopee tidak menjawab.".into()))?.bytes().await.map_err(|_| Problem::Other("Jawaban Shopee terputus.".into()))?;
        let mut j: Value = serde_json::from_slice(&bytes).map_err(|_| Problem::Other("Jawaban Shopee tidak dikenali.".into()))?;
        match j["error"].as_str().unwrap_or_default() {
            "" => Ok(j["response"].take()),
            e if e.contains("permission") => Err(Problem::NoPermission),
            "error_auth" | "invalid_access_token" | "invalid_acceess_token" => Err(Problem::Expired),
            e => Err(Problem::Other(format!("Shopee: {}", j["message"].as_str().filter(|m| !m.is_empty()).unwrap_or(e).replace(token, "").chars().take(200).collect::<String>()))),
        }
    }

    /// Satu halaman percakapan, terbaru dulu. `after`: penanda dari halaman sebelumnya.
    pub async fn conversations(&self, after: Option<&str>) -> Result<(Vec<Conversation>, Option<String>), Problem> {
        // "older" tanpa penanda mulai dari yang terbaru; "latest" justru mulai dari yang tertua.
        let mut q = vec![("direction", "older".into()), ("type", "all".into()), ("page_size", "50".into())];
        q.extend(after.map(|a| ("next_timestamp_nano", a.to_string())));
        let j = self.call(Method::GET, "/api/v2/sellerchat/get_conversation_list", &q, None).await?;
        let rows = j["conversations"].as_array().into_iter().flatten().filter_map(|c| {
            Some(Conversation { id: id(&c["conversation_id"]), buyer_id: id(&c["to_id"]), user_id: String::new(), name: c["to_name"].as_str().unwrap_or_default().into(), last_id: id(&c["latest_message_id"]), last_at: DateTime::from_timestamp_nanos(id(&c["last_message_timestamp"]).parse().ok()?) })
        }).filter(|c| !c.id.is_empty() && !c.buyer_id.is_empty()).collect();
        let next = (j["page_result"]["more"] == true).then(|| id(&j["page_result"]["next_cursor"]["next_message_time_nano"])).filter(|n| !n.is_empty() && n != "0");
        Ok((rows, next))
    }

    /// Pesan terakhir di satu percakapan, lama ke baru.
    pub async fn messages(&self, c: &Conversation) -> Result<Vec<Message>, Problem> {
        let j = self.call(Method::GET, "/api/v2/sellerchat/get_message", &[("conversation_id", c.id.clone()), ("page_size", "50".into())], None).await?;
        let mut out: Vec<Message> = j["messages"].as_array().into_iter().flatten().filter_map(|m| read(m, &c.buyer_id)).collect();
        out.sort_by_key(|m| m.at);
        Ok(out)
    }

    /// Isi obrolan robot, lewat id pesan di dalamnya.
    pub async fn inside(&self, c: &Conversation, ids: &[String]) -> Result<Vec<Message>, Problem> {
        let j = self.call(Method::GET, "/api/v2/sellerchat/get_message", &[("conversation_id", c.id.clone()), ("page_size", "50".into()), ("message_id_list", format!("[{}]", ids.join(",")))], None).await?;
        Ok(j["messages"].as_array().into_iter().flatten().filter_map(|m| read(m, &c.buyer_id)).filter(|m| ids.contains(&m.id)).collect())
    }

    /// Mengembalikan id pesannya. Tidak pernah diulang otomatis: Shopee tidak punya kunci anti-dobel.
    pub async fn send(&self, buyer_id: &str, text: &str) -> Result<String, Problem> {
        let to: i64 = buyer_id.parse().map_err(|_| Problem::Other("Id pembeli tidak wajar.".into()))?;
        let j = self.call(Method::POST, SEND, &[], Some(&json!({"to_id": to, "message_type": "text", "content": {"text": text}}))).await?;
        Some(id(&j["message_id"])).filter(|i| !i.is_empty()).ok_or_else(|| Problem::Other("Shopee tidak memberi nomor pesannya.".into()))
    }

    /// Id semua produk yang tayang beserta waktu perubahannya.
    pub async fn item_list(&self) -> Result<Vec<(String, i64)>, Problem> {
        let (mut out, mut offset) = (vec![], 0);
        loop {
            let j = self.call(Method::GET, "/api/v2/product/get_item_list", &[("offset", offset.to_string()), ("page_size", "100".into()), ("item_status", "NORMAL".into())], None).await?;
            out.extend(j["item"].as_array().into_iter().flatten().map(|i| (id(&i["item_id"]), i["update_time"].as_i64().unwrap_or(0))));
            if j["has_next_page"] != true {
                return Ok(out);
            }
            offset = j["next_offset"].as_i64().unwrap_or(offset + 100);
        }
    }

    /// Nama, deskripsi, harga, dan stok saat ini. Paling banyak 50 id.
    pub async fn items(&self, ids: &[String]) -> Result<Vec<Item>, Problem> {
        let j = self.call(Method::GET, "/api/v2/product/get_item_base_info", &[("item_id_list", ids.join(","))], None).await?;
        let mut out = vec![];
        for b in j["item_list"].as_array().into_iter().flatten() {
            let (item, stock) = (id(&b["item_id"]), |v: &Value| v["stock_info_v2"]["summary_info"]["total_available_stock"].as_i64().unwrap_or(0) as i32);
            let part = |v: &Value, k: &str| v["price_info"][0][k].as_f64().unwrap_or(0.0).round() as i64;
            let price = |v: &Value| part(v, "current_price");
            // Harga sebelum diskon. 0 = sedang tidak diskon.
            let original = |v: &Value| Some(part(v, "original_price")).filter(|o| *o > price(v)).unwrap_or(0);
            let mut models = vec![];
            if b["has_model"] == true {
                let m = self.call(Method::GET, "/api/v2/product/get_model_list", &[("item_id", item.clone())], None).await?;
                let label = |x: &Value| x["model_name"].as_str().filter(|n| !n.is_empty()).map(String::from).unwrap_or_else(|| {
                    x["tier_index"].as_array().into_iter().flatten().enumerate().filter_map(|(i, t)| m["tier_variation"][i]["option_list"][t.as_u64()? as usize]["option"].as_str()).collect::<Vec<_>>().join(", ")
                });
                models = m["model"].as_array().into_iter().flatten().map(|x| Model { name: label(x), price: price(x), original: original(x), stock: stock(x) }).collect();
            }
            let text = match b["description_info"]["extended_description"]["field_list"].as_array() {
                Some(f) => f.iter().filter_map(|f| f["text"].as_str()).collect::<Vec<_>>().join("\n"),
                None => b["description"].as_str().unwrap_or_default().to_string(),
            };
            out.push(Item {
                original: if models.is_empty() { original(b) } else { models.iter().min_by_key(|m| m.price).map_or(0, |m| m.original) },
                price: if models.is_empty() { price(b) } else { models.iter().map(|m| m.price).min().unwrap_or(0) },
                stock: if models.is_empty() { stock(b) } else { models.iter().map(|m| m.stock).sum() },
                image: b["image"]["image_url_list"][0].as_str().filter(|u| u.starts_with("https://")).unwrap_or_default().into(),
                active: b["item_status"] == "NORMAL", name: b["item_name"].as_str().unwrap_or_default().trim().into(), description: text,
                updated: b["update_time"].as_i64().unwrap_or(0), url: format!("https://shopee.co.id/product/{}/{item}", self.shop.external_id), id: item, models,
            });
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Model {
    pub name: String,
    pub price: i64,
    /// Harga sebelum diskon. 0 = sedang tidak diskon.
    #[serde(default)]
    pub original: i64,
    pub stock: i32,
}
#[derive(Debug, Clone)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub description: String,
    pub price: i64,
    pub original: i64,
    pub stock: i32,
    pub models: Vec<Model>,
    pub url: String,
    pub image: String,
    pub active: bool,
    pub updated: i64,
}

fn read(m: &Value, buyer: &str) -> Option<Message> {
    let kind = m["message_type"].as_str().unwrap_or("text").to_string();
    let (text, card) = if kind == "text" { (m["content"]["text"].as_str().unwrap_or_default().trim().to_string(), None) } else { card::shopee(&kind, &m["content"]) };
    let media = card.as_ref().filter(|c| c.kind == "photo" && !c.url.is_empty()).map(|c| c.url.clone());
    // Balasan otomatis Shopee ("di luar jam operasional", FAQ, voucher sambutan) dikirim atas nama toko oleh "server".
    let from = if id(&m["from_id"]) == buyer { From::Buyer } else if m["source"] == "server" || m["source"] == "chatbot" || kind == "crm_order_rate" || kind == "notification" { From::System } else { From::Shop };
    Some(Message { id: id(&m["message_id"]), from, item_id: Some(id(&m["content"]["item_id"])).filter(|i| kind == "item" && !i.is_empty()), media, card, text, kind, at: DateTime::from_timestamp(m["created_timestamp"].as_i64()?, 0)? }).filter(|m| !m.id.is_empty() && !m.text.is_empty())
}
