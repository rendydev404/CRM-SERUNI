//! Isi pesan khusus Shopee dan TikTok, diringkas ke bentuk yang bisa ditampilkan ke tim dan dibaca AI.
use super::{From, Message, id};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ShopCard {
    /// "photo" | "video" | "sticker" | "products" | "order" | "voucher" | "parcel" | "robot" | "note"
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String,
    /// Gambar sampul video.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cover: String,
    /// Nomor pesanan atau kode voucher.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub code: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub products: Vec<CardProduct>,
    /// Obrolan pembeli dengan robot Shopee sebelum disambungkan ke toko.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub talk: Vec<CardLine>,
    /// Pesanannya, bila tercatat di CRM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<CardOrder>,
    /// Pesan di dalam obrolan robot yang isinya belum diambil.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(skip)]
    pub ids: Vec<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct CardProduct {
    pub id: String,
    pub name: String,
    pub image: String,
    pub url: String,
    pub variant: String,
    /// Kosong di TikTok: yang tercatat harga sebelum promo.
    pub price: Option<i64>,
    pub stock: Option<i32>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CardLine {
    pub robot: bool,
    pub text: String,
    /// Alamat foto yang dikirim pembeli ke robot.
    pub photo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<CardProduct>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CardOrder {
    pub status: String,
    pub total: i64,
    pub summary: String,
}

/// Pesanan TikTok langsung dari ERP, terbaru dulu: (nomor, tanggal, isi). ERP yang lambat atau mati tidak boleh menahan layar chat maupun AI.
pub async fn tiktok_orders(erp: Option<&sqlx::PgPool>, numbers: &[String]) -> Vec<(String, String, CardOrder)> {
    let Some(erp) = erp.filter(|_| !numbers.is_empty()) else { return vec![] };
    let q = sqlx::query_as::<_, (String, String, String, i64, String)>("select o.order_ref, to_char(o.ordered_at at time zone 'Asia/Jakarta', 'YYYY-MM-DD'), coalesce(o.mp_status, ''), coalesce(o.subtotal, 0)::bigint, coalesce(left((select string_agg(i.name || case when i.qty > 1 then ' x' || i.qty else '' end, '; ' order by i.id) from order_items i where i.order_id = o.id), 220), '')
        from orders o where o.platform = 'tiktok' and o.order_ref = any($1) order by o.ordered_at desc, o.id desc").bind(numbers).fetch_all(erp);
    match tokio::time::timeout(std::time::Duration::from_secs(2), q).await {
        Ok(Ok(rows)) => rows.into_iter().map(|(no, day, status, total, summary)| {
            let status = match status.as_str() { "UNPAID" => "unpaid", "AWAITING_SHIPMENT" | "ON_HOLD" => "paid", "AWAITING_COLLECTION" => "packed", "IN_TRANSIT" => "shipped", "DELIVERED" => "delivered", "COMPLETED" => "completed", "CANCELLED" => "cancelled", _ => "" };
            (no, day, CardOrder { status: status.into(), total, summary })
        }).collect(),
        Ok(Err(e)) => { tracing::warn!("pesanan TikTok dari ERP: {e}"); vec![] }
        Err(_) => { tracing::warn!("pesanan TikTok dari ERP terlalu lama"); vec![] }
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_string()
}
fn link(v: &Value) -> String {
    v.as_str().filter(|u| u.starts_with("https://") || u.starts_with("http://127.0.0.1")).unwrap_or_default().to_string()
}
fn product(item: String, name: String) -> CardProduct {
    CardProduct { id: item, name, ..Default::default() }
}

/// (tulisan pengganti, kartu) untuk pesan Shopee selain teks biasa. Tulisannya dipakai di daftar chat dan oleh AI.
pub fn shopee(kind: &str, c: &Value) -> (String, Option<ShopCard>) {
    let card = |kind: &str| ShopCard { kind: kind.into(), ..Default::default() };
    let note = |t: &str| (format!("[{t}]"), Some(ShopCard { text: t.into(), ..card("note") }));
    match kind {
        "image" => ("[Foto]".into(), Some(ShopCard { url: link(&c["url"]), ..card("photo") })),
        "image_with_text" => (format!("[Foto] {}", text(&c["text"])).trim().into(), Some(ShopCard { url: link(&c["image_url"]), text: text(&c["text"]), ..card("photo") })),
        "video" => ("[Video]".into(), Some(ShopCard { url: link(&c["video_url"]), cover: link(&c["thumb_url"]), ..card("video") })),
        "sticker" => ("[Stiker]".into(), Some(ShopCard { url: link(&c["image_url"]), ..card("sticker") })),
        "item" => ("[Produk]".into(), Some(ShopCard { products: vec![product(id(&c["item_id"]), String::new())], ..card("products") })),
        "item_list" => {
            let products: Vec<CardProduct> = c["chat_product_infos"].as_array().into_iter().flatten().take(10).map(|p| CardProduct { image: link(&p["thumb_url"]), ..product(id(&p["item_id"]), text(&p["name"])) }).collect();
            (format!("[Produk] {}", products.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join("; ")), Some(ShopCard { products, ..card("products") }))
        }
        "variation_card" => {
            let v = &c["item_card_v2"];
            let m = v["item_model_v2"].as_array().and_then(|a| a.iter().find(|m| m["model_id"] == c["model_id"]).or(a.first())).unwrap_or(&Value::Null);
            // Harga Shopee di kartu dikali 100.000.
            let price = m["display_price"]["discount_price"].as_str().and_then(|p| p.parse::<i64>().ok()).map(|p| p / 100_000);
            let p = CardProduct { variant: text(&m["name"]["text"]), price, stock: m["stock"].as_i64().map(|s| s as i32), ..product(id(&c["product_id"]), text(&v["name"]["text"])) };
            (format!("[Produk] {} (varian {})", p.name, p.variant), Some(ShopCard { products: vec![p], ..card("products") }))
        }
        "out_of_stock_reminder_card" => {
            let p = product(id(&c["product_info"]["item_id"]), text(&c["product_info"]["name"]));
            (format!("[Minta dikabari saat ada stok] {}", p.name), Some(ShopCard { products: vec![p], text: "Pembeli minta dikabari saat ada stok".into(), ..card("products") }))
        }
        "order" => (format!("[Pesanan {}]", id(&c["order_sn"])), Some(ShopCard { code: id(&c["order_sn"]), ..card("order") })),
        "voucher" => (format!("[Voucher {}]", text(&c["voucher_code"])), Some(ShopCard { code: text(&c["voucher_code"]), ..card("voucher") })),
        "extended_markdown" => (text(&c["text"]), None),
        "bundle_message" | "bot_summary_bundle_msg" => ("[Disambungkan dari robot Shopee]".into(), Some(ShopCard { text: text(&c["summary"]["text"]), ids: c["messages"].as_array().into_iter().flatten().map(id).filter(|i| !i.is_empty()).take(40).collect(), ..card("robot") })),
        "faq_liveagent" => note("Pembeli minta dihubungkan ke admin"),
        "crm_order_rate" => note("Shopee mengajak pembeli menilai pesanannya"),
        "notification" => note(if c["notification_type"] == "noti_type_transferred_to_bot" { "Shopee memindahkan chat ini ke robotnya" } else { "Pemberitahuan Shopee" }),
        _ => ("[Pesan khusus Shopee]".into(), None),
    }
}
/// Sama, untuk TikTok.
pub fn tiktok(kind: &str, c: &Value) -> (String, Option<ShopCard>) {
    let card = |kind: &str| ShopCard { kind: kind.into(), ..Default::default() };
    match kind {
        "image" => ("[Foto]".into(), Some(ShopCard { url: link(&c["url"]), ..card("photo") })),
        "video" => ("[Video]".into(), Some(ShopCard { url: link(&c["url"]), cover: link(&c["cover"]), ..card("video") })),
        "emoticons" => ("[Stiker]".into(), Some(ShopCard { url: link(&c["url"]), ..card("sticker") })),
        "product_card" => ("[Produk]".into(), Some(ShopCard { products: vec![product(id(&c["product_id"]), String::new())], ..card("products") })),
        "order_card" => (format!("[Pesanan {}]", id(&c["order_id"])), Some(ShopCard { code: id(&c["order_id"]), ..card("order") })),
        "notification" | "allocated_service" => {
            let t = text(&c["content"]);
            let t = match t.strip_prefix("The chat has been assigned to ") {
                Some(who) => format!("TikTok menyerahkan chat ini ke {who}"),
                None if t.contains("customer inactivity") => "Chat ditutup TikTok karena pembeli tidak membalas".into(),
                None if t.contains("ended by customer service") => "Chat ditutup admin".into(),
                None => t,
            };
            ("[Pesan khusus TikTok]".into(), (!t.is_empty()).then(|| ShopCard { text: t, ..card("note") }))
        }
        k if k.starts_with("logistics") => (format!("[Info pengiriman pesanan {}]", id(&c["order_id"])), Some(ShopCard { code: id(&c["order_id"]), ..card("parcel") })),
        _ => ("[Pesan khusus TikTok]".into(), None),
    }
}

/// Susun obrolan robot dari pesan di dalamnya. Tulisannya kosong dari pembeli = tidak ada yang perlu dijawab.
pub fn robot(summary: &str, mut inside: Vec<Message>) -> (String, ShopCard) {
    inside.sort_by_key(|m| m.at);
    let talk: Vec<CardLine> = inside.into_iter().filter(|m| !m.kind.starts_with("faq_")).map(|m| CardLine { robot: m.from != From::Buyer, product: m.card.as_ref().and_then(|c| c.products.first().cloned()), photo: m.media.unwrap_or_default(), text: m.text.chars().take(900).collect() }).collect();
    let asked = talk.iter().any(|l| !l.robot && (!l.text.starts_with('[') || !l.photo.is_empty()));
    let text = if asked { format!("[Obrolan dengan robot Shopee]\n{}", talk.iter().map(|l| format!("{}: {}", if l.robot { "Robot" } else { "Pembeli" }, l.text.replace('\n', " "))).collect::<Vec<_>>().join("\n")) } else { "[Disambungkan dari robot Shopee]".into() };
    (text, ShopCard { kind: "robot".into(), text: summary.into(), talk, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn kartu_shopee() {
        let (t, c) = shopee("variation_card", &json!({"product_id": 9, "model_id": 2, "item_card_v2": {"name": {"text": "Facial Wash"}, "item_model_v2": [{"model_id": 1}, {"model_id": 2, "name": {"text": "1 PCS"}, "stock": 4, "display_price": {"discount_price": "5280000000"}}]}}));
        assert_eq!(t, "[Produk] Facial Wash (varian 1 PCS)");
        assert_eq!(c.unwrap().products[0], CardProduct { id: "9".into(), name: "Facial Wash".into(), variant: "1 PCS".into(), price: Some(52_800), stock: Some(4), ..Default::default() });
        assert_eq!(shopee("bundle_message", &json!({"messages": ["1", "2"]})).1.unwrap().ids, ["1", "2"]);
        assert!(shopee("jenis_baru", &json!({})).1.is_none());
        // Alamat yang bukan https tidak pernah ditampilkan.
        assert_eq!(shopee("sticker", &json!({"image_url": "javascript:alert(1)"})).1.unwrap().url, "");
    }
    #[test]
    fn kartu_tiktok() {
        assert_eq!(tiktok("allocated_service", &json!({"content": "The chat has been assigned to Admin"})).1.unwrap().text, "TikTok menyerahkan chat ini ke Admin");
        assert_eq!(tiktok("order_card", &json!({"order_id": "588"})).0, "[Pesanan 588]");
        assert!(tiktok("other", &json!({"content": "[Other]"})).1.is_none() && tiktok("notification", &json!({"content": ""})).1.is_none());
    }
}
