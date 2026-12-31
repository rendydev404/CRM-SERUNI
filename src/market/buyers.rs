//! Pembeli TikTok Shop. Nama dan nomor HP-nya disensor, tetapi `user_id`-nya tetap dan sama di pesanan, di chat, dan di semua toko.
//! ERP tidak menyimpannya, jadi ditanyakan ke TikTok: sekali untuk tiap pesanan.
use super::{Problem, Shop, shops, tiktok::Tiktok};
use crate::{erp, state::AppState};
use futures_util::future::try_join_all;
use sqlx::PgPool;
use std::{collections::HashMap, time::Duration};

const BATCH: usize = 1000;
/// Paling banyak pesanan per permintaan, menurut TikTok.
const PER_CALL: usize = 50;
/// Permintaan bersamaan. ERP memakai jatah yang sama, jadi tidak dihabiskan.
const AT_ONCE: usize = 4;

pub async fn worker(st: AppState) {
    while st.cfg.market.is_some() && st.erp.is_some() {
        if let Err(e) = round(&st).await {
            tracing::warn!("pembeli TikTok: {e:#}");
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

/// Satu putaran untuk semua toko TikTok, bergantian. Toko yang gagal tidak menahan yang lain. Hasilnya jumlah pesanan yang dibaca.
pub async fn round(st: &AppState) -> anyhow::Result<usize> {
    let (Some(m), Some(erp)) = (&st.cfg.market, &st.erp) else { return Ok(0) };
    let mut count = 0;
    for shop in shops(erp, &m.erp_key).await?.iter().filter(|s| s.platform == "tiktok") {
        let Some((_, app)) = m.tiktok.iter().find(|a| a.0 == shop.app_slot) else { continue };
        let t = Tiktok { http: &st.http, app, shop };
        if let Err(e) = chats(&st.db, &t).await && e.downcast_ref() != Some(&Problem::NoPermission) {
            tracing::warn!("pembeli di chat {}: {e:#}", shop.name);
        }
        match orders(&st.db, erp, &t).await {
            Ok(n) => count += n,
            Err(e) => tracing::warn!("pembeli {}: {e:#}", shop.name),
        }
    }
    if count > 5000 {
        erp::settle(&st.db).await?;
    }
    Ok(count)
}

/// Chat yang tersimpan sebelum `user_id` ikut dicatat: daftarnya dibaca sekali sampai habis.
async fn chats(db: &PgPool, t: &Tiktok<'_>) -> anyhow::Result<()> {
    let open = async || sqlx::query_scalar::<_, bool>("select exists (select 1 from shop_chats where channel = 'tiktok' and shop_id = $1 and user_id is null)").bind(t.shop.id).fetch_one(db).await;
    let mut after = None;
    while open().await? {
        let (rows, next) = t.conversations(after.as_deref()).await?;
        let mut tx = db.begin().await?;
        let ids: Vec<String> = sqlx::query_scalar("update shop_chats c set user_id = t.buyer from unnest($1::text[], $2::text[]) t (id, buyer) where c.channel = 'tiktok' and c.remote_id = t.id and t.buyer <> '' and c.user_id is null returning c.user_id")
            .bind(rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>()).bind(rows.iter().map(|r| r.user_id.as_str()).collect::<Vec<_>>()).fetch_all(&mut *tx).await?;
        erp::name_tiktok(&mut tx, &ids).await?;
        if next.is_none() {
            sqlx::query("update shop_chats set user_id = '' where channel = 'tiktok' and shop_id = $1 and user_id is null").bind(t.shop.id).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        after = next;
        if after.is_none() {
            break;
        }
    }
    Ok(())
}

async fn orders(db: &PgPool, from: &PgPool, t: &Tiktok<'_>) -> anyhow::Result<usize> {
    let Shop { id, app_slot, .. } = t.shop;
    let (key, channel) = (format!("erp_tiktok_{id}"), erp::source("tiktok", *app_slot, ""));
    let which = format!("o.platform = 'tiktok' and o.shop_id = {id} and not {}", erp::KNOWN);
    let mut cur = erp::saved::<erp::Cursor>(db, &key).await?.unwrap_or_default();
    let mut count = 0;
    loop {
        let mut b = erp::read(from, &cur, &which, BATCH).await?;
        count += b.rows.len();
        // Pesanan yang hanya berganti status sudah diketahui pembelinya.
        let numbers: Vec<&str> = b.rows.iter().map(|r| r.order_no.as_str()).collect();
        let mut buyers: HashMap<String, String> = sqlx::query_as::<_, (String, String)>("select o.order_no, c.tiktok_id from orders o join customers c on c.id = o.customer_id where o.channel = $1 and o.order_no = any($2) and c.tiktok_id is not null")
            .bind(channel).bind(&numbers).fetch_all(db).await?.into_iter().collect();
        let unknown: Vec<&str> = numbers.into_iter().filter(|n| !buyers.contains_key(*n)).collect();
        let calls: Vec<String> = unknown.chunks(PER_CALL).map(|c| c.join(",")).collect();
        for some in calls.chunks(AT_ONCE) {
            buyers.extend(try_join_all(some.iter().map(|c| t.buyers(c))).await?.into_iter().flatten());
        }
        for r in &mut b.rows {
            r.buyer = buyers.remove(&r.order_no).unwrap_or_default();
        }
        let lost = b.rows.iter().filter(|r| r.buyer.is_empty()).count();
        if lost > 0 {
            tracing::info!("{lost} pesanan {channel} tidak lagi diberikan TikTok");
        }
        cur = b.next;
        let mut tx = db.begin().await?;
        erp::store(&mut tx, &b.rows, b.items).await?;
        erp::keep(&mut tx, &key, serde_json::to_value(&cur)?).await?;
        tx.commit().await?;
        if !b.full {
            return Ok(count);
        }
    }
}
