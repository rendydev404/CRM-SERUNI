//! Foto, video, pesan suara, dokumen, stiker, lokasi, dan kontak di chat WhatsApp. Alamat berkasnya datang lewat webhook SendWia;
//! yang terlewat dikejar dari daftar pesan masuknya. Berkasnya sendiri tidak disalin: browser mengambilnya langsung dari SendWia.
use crate::{config::SendWia, phone, sendwia, state::AppState};
use chrono::{DateTime, TimeDelta, Utc};
use reqwest::{Method, Url};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Json as Jsonb};
use std::collections::{HashMap, HashSet};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WaMedia {
    /// "photo" | "video" | "audio" | "file" | "sticker" | "location" | "contact" | "reaction" | "edit" | "order" (keranjang dari katalog WhatsApp)
    pub kind: String,
    /// Kosong: isinya hanya tulisan, misalnya kartu kontak.
    pub url: String,
    /// Nama berkas, tempat, atau orangnya; emoji reaksinya; atau tulisannya setelah disunting.
    pub name: String,
}

/// Label ChatGerCep di baris terakhir pesan yang membawa media.
const LABELS: [(&str, &str); 10] = [("photo", "Foto"), ("video", "Video"), ("audio", "Audio"), ("file", "Dokumen"), ("sticker", "Stiker"), ("location", "Lokasi"), ("contact", "Kontak"), ("reaction", "Reaction"), ("edit", "Edit"), ("order", "Order")];
/// Label untuk jenis yang tidak dikenal ChatGerCep.
const OTHER: &str = "Lampiran media";
/// Kedua catatan berselisih sekitar satu detik.
const APART: TimeDelta = TimeDelta::seconds(20);

fn label(text: &str) -> Option<&str> {
    let l = text.lines().last()?.trim().strip_prefix('[')?.strip_suffix(']')?;
    (l == OTHER || LABELS.iter().any(|x| x.1 == l)).then_some(l)
}
/// Tulisan pesannya tanpa label, untuk tampil di bawah medianya.
pub fn caption(text: &str) -> &str {
    if label(text).is_none() { return text }
    text.trim_end().rsplit_once('\n').map_or("", |t| t.0.trim_end())
}

#[derive(Debug, PartialEq)]
struct Found {
    id: String,
    key: String,
    out: bool,
    media: WaMedia,
    caption: String,
    at: DateTime<Utc>,
}
/// Hanya berkas di penyimpanan SendWia: alamat lain tidak pernah dibuka browser tim.
fn stored(v: &Value) -> String {
    let ok = |u: &Url| u.scheme() == "https" && u.host_str() == Some("media.sendwia.com");
    v.as_str().filter(|u| u.len() <= 1000).and_then(|u| Url::parse(u).ok()).filter(ok).map(String::from).unwrap_or_default()
}
/// Nama isian yang terisi, dua tingkat: "from, reaction(emoji, message_id)".
fn shape(d: &Value) -> String {
    let keys = |v: &Value| v.as_object().map(|o| o.iter().filter(|(_, v)| !v.is_null() && *v != "").map(|(k, _)| k.clone()).collect::<Vec<_>>()).unwrap_or_default();
    keys(d).into_iter().map(|k| { let inner = keys(&d[&k]); if inner.is_empty() { k } else { format!("{k}({})", inner.join(", ")) } }).collect::<Vec<_>>().join(", ")
}
/// Isi webhook, atau satu baris daftar pesan masuk. None = bukan media, atau berkasnya tidak ada.
fn read(d: &Value, out: bool) -> Option<Found> {
    let kind = match d["type"].as_str()? {
        "image" => "photo",
        "video" => "video",
        "audio" | "voice" | "ptt" => "audio",
        "document" => "file",
        "sticker" => "sticker",
        "location" => "location",
        "contact" | "contacts" => "contact",
        "reaction" => "reaction",
        "edit" | "edited" => "edit",
        "order" => "order",
        _ => return None,
    };
    if d["chat_type"] == "group" {
        return None;
    }
    let text = |v: &Value| v.as_str().unwrap_or_default().trim().chars().take(200).collect::<String>();
    let first = |keys: &[&str]| keys.iter().map(|k| text(&d[*k])).find(|t| !t.is_empty()).unwrap_or_default();
    let (mut url, mut name) = (stored(&d["media_url"]), first(&["media_filename", "filename", "media_name"]));
    match kind {
        "location" => {
            let l = if d["location"].is_object() { &d["location"] } else { d };
            if let (Some(a), Some(b)) = (l["latitude"].as_f64(), l["longitude"].as_f64()) {
                url = format!("https://www.google.com/maps?q={a},{b}");
            }
            name = [text(&l["name"]), text(&l["address"])].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
        }
        "contact" => {
            let c = &d["contacts"][0];
            name = [text(&c["name"]["formatted_name"]), text(&c["phones"][0]["phone"])].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
        }
        "reaction" | "edit" => {
            let part = &d[kind];
            let long = |v: &Value| v.as_str().unwrap_or_default().trim().chars().take(4000).collect::<String>();
            name = [&part["emoji"], &d["emoji"], &part["text"], &part["body"], &part["message"]["text"], &d["new_text"], &d["edited_text"], &d["body"], &d["text"]].into_iter().map(long).find(|t| !t.is_empty()).unwrap_or_default();
            url.clear();
            if name.is_empty() {
                // Bentuknya tidak tertulis di panduan SendWia. Yang dicatat hanya nama isiannya, tanpa isinya.
                tracing::info!("isi {kind} dari SendWia tidak dikenali, isiannya: {}", shape(d));
            }
        }
        "order" => {
            url.clear();
            let items = d["order"]["product_items"].as_array().or(d["product_items"].as_array()).cloned().unwrap_or_default();
            let number = |v: &Value| v.as_f64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0.0);
            let (count, total) = items.iter().fold((0.0, 0.0), |(n, t), i| (n + number(&i["quantity"]), t + number(&i["quantity"]) * number(&i["item_price"])));
            name = [(count > 0.0).then(|| format!("{count} barang")), (total > 0.0).then(|| crate::wa::rupiah(total as i64))].into_iter().flatten().collect::<Vec<_>>().join(", ");
            if name.is_empty() {
                tracing::info!("isi order dari SendWia tidak dikenali, isiannya: {}", shape(d));
            }
        }
        _ if url.is_empty() => return None,
        _ => {}
    }
    let at = first(&["received_at", "sent_at", "created_at"]);
    Some(Found {
        id: d["message_id"].as_str().filter(|i| !i.is_empty())?.into(),
        key: phone::key(d[if out { "to" } else { "from" }].as_str()?)?,
        out,
        media: WaMedia { kind: kind.into(), url, name },
        caption: if matches!(kind, "reaction" | "edit") { String::new() } else { d["text"].as_str().unwrap_or_default().trim().into() },
        at: DateTime::parse_from_rfc3339(&at).map_or_else(|_| Utc::now(), |t| t.with_timezone(&Utc)),
    })
}

async fn save(db: &PgPool, list: &[Found]) -> sqlx::Result<u64> {
    let col = |f: &dyn Fn(&Found) -> String| list.iter().map(f).collect::<Vec<_>>();
    Ok(sqlx::query("insert into wa_media (message_id, phone_key, by, kind, url, name, caption, at) select * from unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[], $8::timestamptz[]) on conflict (message_id) do nothing")
        .bind(col(&|f| f.id.clone())).bind(col(&|f| f.key.clone())).bind(col(&|f| if f.out { "admin" } else { "customer" }.into())).bind(col(&|f| f.media.kind.clone()))
        .bind(col(&|f| f.media.url.clone())).bind(col(&|f| f.media.name.clone())).bind(col(&|f| f.caption.clone())).bind(list.iter().map(|f| f.at).collect::<Vec<_>>()).execute(db).await?.rows_affected())
}

/// Kabar pesan dari webhook. `out`: dikirim admin dari HP atau dasbor SendWia.
pub async fn note(st: &AppState, d: &Value, out: bool) -> sqlx::Result<()> {
    let ours = st.cfg.wa.as_ref().and_then(|w| w.account.get());
    if ours.is_some() && d["account_id"].as_str().is_some_and(|a| Some(a) != ours.as_deref()) {
        return Ok(());
    }
    if let Some(f) = read(d, out)
        && save(&st.db, &[f]).await? > 0
        && link(&st.db).await?
    {
        st.tell("chat");
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Loose {
    message_id: String,
    chat_id: i64,
    out: bool,
    kind: String,
    caption: String,
    at: DateTime<Utc>,
}
type Line = (i64, i64, bool, String, DateTime<Utc>);

/// Pasangkan media dengan pesannya di chat. Keduanya berurutan, jadi beberapa foto di detik yang sama tidak tertukar.
pub async fn link(db: &PgPool) -> sqlx::Result<bool> {
    let loose: Vec<Loose> = sqlx::query_as("select w.message_id, c.id as chat_id, w.by = 'admin' as out, w.kind, w.caption, w.at from wa_media w join chats c on c.phone_key = w.phone_key
        where w.chat_message_id is null and w.at > now() - interval '30 days' order by w.at, w.seq").fetch_all(db).await?;
    let Some(first) = loose.first() else { return Ok(false) };
    let chats: Vec<i64> = loose.iter().map(|l| l.chat_id).collect::<HashSet<_>>().into_iter().collect();
    let lines: Vec<Line> = sqlx::query_as("select m.id, m.chat_id, m.by <> 'customer', m.text, m.at from chat_messages m where m.chat_id = any($1) and m.at >= $2 and not exists (select 1 from wa_media w where w.chat_message_id = m.id) order by m.id")
        .bind(chats).bind(first.at - APART).fetch_all(db).await?;
    let mut by_chat: HashMap<i64, Vec<&Line>> = HashMap::new();
    for l in &lines {
        by_chat.entry(l.1).or_default().push(l);
    }
    let plain = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let (mut media, mut message) = (vec![], vec![]);
    for w in &loose {
        let Some(list) = by_chat.get_mut(&w.chat_id) else { continue };
        let want = LABELS.iter().find(|l| l.0 == w.kind).map_or(OTHER, |l| l.1);
        let fits = |l: &&Line| l.2 == w.out && (l.4 - w.at).abs() <= APART
            && if w.caption.is_empty() { label(&l.3).is_some_and(|x| x == want || x == OTHER) } else { plain(&l.3).contains(&plain(&w.caption)) };
        if let Some(i) = list.iter().position(fits) {
            media.push(w.message_id.clone());
            message.push(list.remove(i).0);
        }
    }
    if media.is_empty() {
        return Ok(false);
    }
    sqlx::query("update wa_media w set chat_message_id = t.m from unnest($1::text[], $2::bigint[]) t (id, m) where w.message_id = t.id").bind(media).bind(message).execute(db).await?;
    Ok(true)
}

/// Batas halaman sekali kejar (100 pesan per halaman).
const PAGES: usize = 30;
/// Kejar pesan masuk yang kabarnya terlewat. Pertama kali: sejauh chat yang sudah tersimpan.
pub async fn catch_up(st: &AppState) -> anyhow::Result<()> {
    let Some(sw) = st.cfg.wa.as_ref().filter(|w| w.live) else { return Ok(()) };
    let Some(ours) = sw.account.get() else { return Ok(()) };
    let (last, since): (Option<Jsonb<i64>>, Option<DateTime<Utc>>) = sqlx::query_as("select (select value from settings where key = 'wa_inbound'), (select min(at) from chat_messages)").fetch_one(&st.db).await?;
    let Some(since) = since else { return Ok(()) };
    let (mut newest, mut found) = (last.as_ref().map_or(0, |l| l.0), vec![]);
    let mut cursor: Option<String> = None;
    for _ in 0..PAGES {
        let j = inbound(st, sw, cursor.as_deref()).await?;
        let rows = j["data"].as_array().cloned().unwrap_or_default();
        let number = |m: &Value| m["id"].as_str().and_then(|i| i.trim_start_matches("in_").parse::<i64>().ok()).unwrap_or(0);
        newest = rows.iter().map(number).max().unwrap_or(0).max(newest);
        let before = |m: &Value| m["received_at"].as_str().and_then(|t| DateTime::parse_from_rfc3339(t).ok()).is_some_and(|t| t < since - APART);
        let done = rows.iter().any(|m| last.as_ref().is_some_and(|l| number(m) <= l.0) || before(m));
        found.extend(rows.iter().filter(|m| m["account_id"] == ours.as_str() && !before(m)).filter_map(|m| read(m, false)));
        cursor = j["next_cursor"].as_str().map(String::from);
        if done || cursor.is_none() || j["has_more"] != true {
            break;
        }
    }
    // Daftarnya terbaru dulu; disimpan menurut urutan datangnya.
    found.reverse();
    let new = save(&st.db, &found).await?;
    sqlx::query("insert into settings (key, value) values ('wa_inbound', $1) on conflict (key) do update set value = excluded.value, updated_at = now() where settings.value <> excluded.value").bind(json!(newest)).execute(&st.db).await?;
    if new > 0 && link(&st.db).await? {
        st.tell("chat");
    }
    Ok(())
}
async fn inbound(st: &AppState, sw: &SendWia, cursor: Option<&str>) -> anyhow::Result<Value> {
    let next = cursor.map(|c| format!("&cursor={c}")).unwrap_or_default();
    sendwia::call(&st.http, sw, Method::GET, &format!("/messages/inbound?limit=100{next}"), None, None).await.map_err(|e| anyhow::anyhow!(e.text))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn label_dan_tulisan_dipisah() {
        assert_eq!([caption("[Foto]"), caption("ini kak\nyang pecah\n[Foto]"), caption("[Lampiran media]"), caption("tanpa label"), caption("harga [promo]")], ["", "ini kak\nyang pecah", "", "tanpa label", "harga [promo]"]);
    }
    #[test]
    fn hanya_berkas_sendwia_yang_dibuka() {
        let d = |kind: &str, url: &str| json!({"type": kind, "from": "6281200000001", "message_id": "w", "media_url": url, "received_at": "2026-12-31T07:00:00Z"});
        assert_eq!(read(&d("image", "https://media.sendwia.com/a.jpeg"), false).unwrap().media, WaMedia { kind: "photo".into(), url: "https://media.sendwia.com/a.jpeg".into(), name: String::new() });
        for url in ["", "http://media.sendwia.com/a.jpeg", "https://media.sendwia.com.jahat.test/a.jpeg", "https://jahat.test/media.sendwia.com", "javascript:alert(1)"] {
            assert_eq!(read(&d("image", url), false), None, "{url}");
        }
        assert_eq!(read(&d("text", ""), false), None);
        let l = json!({"type": "location", "to": "6281200000001", "message_id": "w", "location": {"latitude": -6.2, "longitude": 106.8, "name": "Rumah"}});
        let r = |d: Value| read(&json!({"type": d["type"], "from": "6281200000001", "message_id": "w", "reaction": d["reaction"], "text": d["text"], "media_url": "https://media.sendwia.com/a.jpeg"}), false).map(|f| (f.media.kind, f.media.name, f.media.url, f.caption));
        assert_eq!(r(json!({"type": "reaction", "reaction": {"emoji": "❤️"}})), Some(("reaction".into(), "❤️".into(), String::new(), String::new())));
        assert_eq!(r(json!({"type": "edit", "text": "yang isi 3"})), Some(("edit".into(), "yang isi 3".into(), String::new(), String::new())));
        let o = json!({"type": "order", "from": "6281200000001", "message_id": "w", "order": {"product_items": [{"quantity": 2, "item_price": 45000}, {"quantity": "1", "item_price": "60000"}]}});
        assert_eq!(read(&o, false).unwrap().media.name, "3 barang, Rp 150.000");
        assert_eq!(shape(&json!({"a": 1, "b": null, "reaction": {"x": "y"}})), "a, reaction(x)");
        assert_eq!(read(&l, true).unwrap().media, WaMedia { kind: "location".into(), url: "https://www.google.com/maps?q=-6.2,106.8".into(), name: "Rumah".into() });
    }
}
