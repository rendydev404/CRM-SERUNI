//! Status tiap pesan keluar (terkirim, sampai, dibaca, gagal) dari SendWia, termasuk balasan AI dan pesan dari ERP.
//! Kabar baru datang lewat webhook; daftar ini untuk mengenali pesannya dan mengejar kabar yang terlewat.
use crate::{config::SendWia, phone, sendwia, state::AppState};
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use std::{collections::{HashMap, HashSet}, time::Duration};

/// Urutan kemajuan. Kabar yang terlambat tidak memundurkan status.
const RANK: &str = "array_position(array['sent', 'delivered', 'read', 'failed'], ";

/// Ambil yang baru dari SendWia, lalu cocokkan dengan isi chat. true = masih ada yang belum sempat dicocokkan.
pub async fn sync(st: &AppState) -> anyhow::Result<bool> {
    // Hanya di server produksi: komputer pengembang tidak menyalin nomor customer sungguhan.
    let Some(sw) = st.cfg.wa.as_ref().filter(|w| w.live) else { return Ok(false) };
    let Some(from) = sw.account.get() else { return Ok(false) };
    // Satu pengambilan saja pada satu waktu; yang datang selagi berjalan cukup menunggu putaran berikutnya.
    let Ok(_busy) = st.outbox_sync.try_lock() else { return Ok(false) };
    let mut cursor: Option<String> = None;
    loop {
        let next = cursor.as_deref().map(|c| format!("&cursor={c}")).unwrap_or_default();
        let j = sendwia::call(&st.http, sw, reqwest::Method::GET, &format!("/messages?limit=100&from={from}{next}"), None, None).await.map_err(|e| anyhow::anyhow!(e.text))?;
        let rows = j["data"].as_array().cloned().unwrap_or_default();
        let fresh = store(&st.db, &rows).await?;
        cursor = j["next_cursor"].as_str().map(String::from);
        // Terbaru dulu: halaman tanpa pesan baru berarti sisanya sudah tersimpan.
        if fresh == 0 || cursor.is_none() || j["has_more"] != true {
            break;
        }
    }
    link(st, sw).await
}

async fn store(db: &PgPool, rows: &[Value]) -> sqlx::Result<usize> {
    let (mut id, mut refs, mut key, mut status, mut error, mut template, mut at) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    for m in rows.iter().filter(|m| m["direction"] == "out") {
        let text = |k: &str| m[k].as_str().unwrap_or_default().to_string();
        let time = m["sent_at"].as_str().or(m["created_at"].as_str()).and_then(|t| DateTime::parse_from_rfc3339(t).ok());
        let (Some(k), Some(t)) = (phone::key(&text("to")), time) else { continue };
        if text("message_id").is_empty() || !["sent", "delivered", "read", "failed"].contains(&text("status").as_str()) {
            continue;
        }
        id.push(text("message_id"));
        refs.push(text("id"));
        key.push(k);
        status.push(text("status"));
        error.push(m["error"]["message"].as_str().or(m["error"].as_str()).map(String::from));
        template.push(m["template_id"].as_i64());
        at.push(t.with_timezone(&Utc));
    }
    let new: Vec<bool> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("insert into wa_outbox as o (message_id, ref, phone_key, status, error, template_id, at)
        select distinct on (id) * from unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::text[], $6::bigint[], $7::timestamptz[]) t(id, ref, k, s, e, tpl, at)
        on conflict (message_id) do update set status = case when {RANK} excluded.status) > {RANK} o.status) then excluded.status else o.status end, error = coalesce(excluded.error, o.error) returning xmax = 0")))
        .bind(id).bind(refs).bind(key).bind(status).bind(error).bind(template).bind(at).fetch_all(db).await?;
    Ok(new.iter().filter(|n| **n).count())
}

#[derive(sqlx::FromRow)]
struct Pair {
    message_id: String,
    r#ref: String,
    template: bool,
    id: i64,
    text: String,
}
/// Isi yang ditanyakan ke SendWia per putaran. Sisanya menyusul semenit kemudian.
const ASK: usize = 40;

/// Pasangkan pesan SendWia dengan isi chat untuk nomor yang sama. Keduanya dicatat berselisih sekitar 2 detik.
/// Bila calonnya lebih dari satu, isinya dibandingkan:
/// tanda "Dibaca" di pesan yang salah lebih buruk daripada tidak ada tanda.
async fn link(st: &AppState, sw: &SendWia) -> anyhow::Result<bool> {
    let pairs: Vec<Pair> = sqlx::query_as("select o.message_id, o.ref, o.template_id is not null as template, m.id, m.text from wa_outbox o join chats c on c.phone_key = o.phone_key
            join chat_messages m on m.chat_id = c.id and m.by <> 'customer' and m.at between o.at - interval '20 seconds' and o.at + interval '20 seconds'
        where o.chat_message_id is null and not o.checked and not exists (select 1 from wa_outbox x where x.chat_message_id = m.id) and not exists (select 1 from wa_messages w where w.external_id = o.message_id)
        order by o.at desc, o.message_id, abs(extract(epoch from o.at - m.at)), m.id").fetch_all(&st.db).await?;
    let mut rivals: HashMap<i64, usize> = HashMap::new();
    for p in &pairs {
        *rivals.entry(p.id).or_default() += 1;
    }
    let (mut used, mut asked, mut slow, mut left) = (HashSet::new(), 0, 0, false);
    for group in pairs.chunk_by(|a, b| a.message_id == b.message_id) {
        let o = &group[0];
        let found = if group.len() == 1 && rivals[&o.id] == 1 {
            Some(o.id)
        } else {
            if asked == ASK || slow == 3 {
                left = true;
                continue;
            }
            asked += 1;
            // SendWia kadang lambat. Yang tidak terjawab dicoba lagi di putaran berikutnya, tanpa menahan yang lain.
            let Ok(j) = sendwia::call(&st.http, sw, reqwest::Method::GET, &format!("/messages/{}", o.r#ref), None, None).await else {
                slow += 1;
                left = true;
                continue;
            };
            let body = plain(j["data"]["body"].as_str().unwrap_or_default());
            let free = group.iter().filter(|p| !used.contains(&p.id));
            // Isi template di SendWia masih berupa penanda, jadi tidak bisa dibandingkan.
            // Satu jawaban AI bisa dikirim sebagai beberapa pesan: cukup menjadi bagiannya.
            if o.template { free.map(|p| p.id).next() } else { free.filter(|p| !body.is_empty() && plain(&p.text).contains(&body)).map(|p| p.id).next() }
        };
        match found.filter(|id| used.insert(*id)) {
            Some(id) => sqlx::query("update wa_outbox set chat_message_id = $2 where message_id = $1").bind(&o.message_id).bind(id).execute(&st.db).await?,
            None => sqlx::query("update wa_outbox set checked = true where message_id = $1 and at < now() - interval '10 minutes'").bind(&o.message_id).execute(&st.db).await?,
        };
    }
    if !used.is_empty() {
        st.tell("chat");
    }
    Ok(left)
}
fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Kabar dari webhook. false = pesannya belum dikenal, jadi chat perlu disamakan.
pub async fn update(st: &AppState, message: &str, status: &str, error: Option<&str>) -> sqlx::Result<bool> {
    let (changed, known): (bool, bool) = sqlx::query_as(sqlx::AssertSqlSafe(format!("with u as (update wa_outbox set status = $2, error = coalesce($3, error) where message_id = $1 and {RANK} $2) > {RANK} status) returning 1)
        select exists(select 1 from u), exists(select 1 from wa_outbox where message_id = $1) or exists(select 1 from wa_messages where external_id = $1)"))).bind(message).bind(status).bind(error).fetch_one(&st.db).await?;
    if changed {
        st.tell("chat");
    }
    Ok(known)
}

pub fn spawn(st: &AppState) {
    let st = st.clone();
    tokio::spawn(async move {
        // Pesannya baru saja dicatat ChatGerCep; beri SendWia waktu sebentar.
        tokio::time::sleep(Duration::from_secs(2)).await;
        if let Err(e) = sync(&st).await {
            tracing::warn!("status pesan: {e:#}");
        }
    });
}
