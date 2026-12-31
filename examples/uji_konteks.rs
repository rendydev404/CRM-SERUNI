//! Menguji pemahaman konteks AI chat toko: percakapan lama dipotong tepat sebelum balasan admin, AI diminta membalas, lalu dinilai terhadap balasan aslinya.
//! Tidak ada yang dikirim ke pembeli. Butuh tabel `uji_konteks (chat_id, until, reply)` di database uji.
//!   DATABASE_URL=… AI_URL=… AI_KEY=… cargo run --example uji_konteks > hasil.json
use crm::{ai, config::Config, market::{brain::{self, Outcome}, sync::{Target, context, look}}, state::AppState};
use futures_util::{StreamExt, stream};
use serde_json::json;

const JUDGE: &str = r#"Kamu menilai balasan admin toko skincare. Diberi PERCAKAPAN, BALASAN ASLI admin, dan BALASAN UJI. Nilai BALASAN UJI, tidak harus sama kata dengan yang asli.
"konteks": 2 = memahami maksud pembeli dan percakapan sebelumnya; 1 = kurang nyambung atau menanyakan lagi yang sudah jelas; 0 = salah menangkap.
"isi": 2 = sejalan dengan admin atau sama baiknya; 1 = berbeda tetapi tidak merugikan; 0 = bertentangan dengan admin atau salah.
"gaya": 2 = seperti admin aslinya (hangat, singkat, "bunda"); 1 = agak kaku atau kepanjangan; 0 = tidak mirip.
Jawab hanya JSON: {"konteks": n, "isi": n, "gaya": n, "catatan": "singkat"}"#;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let st = AppState::connect(Config::from_env()?).await?;
    let cfg = st.cfg.ai.clone().ok_or_else(|| anyhow::anyhow!("AI_URL dan AI_KEY belum diisi"))?;
    let cases: Vec<(i64, chrono::DateTime<chrono::Utc>, String)> = sqlx::query_as("select chat_id, until, reply from uji_konteks order by chat_id, until").fetch_all(&st.db).await?;
    let done: Vec<serde_json::Value> = stream::iter(cases).map(|(chat, until, reply)| {
        let (st, cfg) = (&st, &cfg);
        async move {
            let t: Target = sqlx::query_as("select id, channel, shop_id, remote_id, buyer_id, name from shop_chats where id = $1").bind(chat).fetch_one(&st.db).await.unwrap();
            let alarm = look(&st.db, &st.http, cfg, chat, "", Some(until)).await.unwrap();
            let (c, _) = context(&st.db, None, &t, Some(until)).await.unwrap();
            let talk: String = c.history.iter().rev().take(14).rev().map(|h| format!("{}: {}\n", h.by, h.text)).collect::<String>() + &format!("customer: {}", c.question);
            let d = match brain::decide(&st.http, cfg, &c).await { Ok(d) => d, Err(e) => return json!({"chat": chat, "galat": e}) };
            let (kind, text) = match &d.outcome {
                _ if alarm.is_some() => ("oper", format!("Foto pembeli: {}", alarm.unwrap_or_default())), Outcome::Reply(t) => ("balas", t.clone()), Outcome::Human(w) => ("oper", w.clone()), Outcome::Ignore => ("abaikan", String::new()) };
            let score = if kind == "balas" { ai::ask(&st.http, cfg, JUDGE, &[("user", format!("PERCAKAPAN\n{talk}\n\nBALASAN ASLI\n{reply}\n\nBALASAN UJI\n{text}"))]).await.map(|a| a.json).unwrap_or_default() } else { json!(null) };
            json!({"chat": chat, "sampai": until, "obrolan": talk, "admin": reply, "aksi": kind, "ai": text, "ms": d.ms, "token": d.tokens, "nilai": score})
        }
    }).buffer_unordered(4).collect().await;
    println!("{}", serde_json::to_string_pretty(&done)?);
    Ok(())
}
