//! Menyalin chat dan produk toko, lalu membalas atau menyiapkan draf dengan AI.
use super::{Conversation, From, Message, Problem, Shop, card::{self, ShopCard}, brain::{self, Context, Outcome}, guard::Product, shopee::{Item, Shopee}, shops, tiktok::Tiktok, twin, vision};
use crate::{config::{Ai, Market}, state::AppState};
use chrono::{DateTime, Utc};
use sqlx::{PgPool, types::Json as Jsonb};
use std::{collections::HashMap, time::{Duration, Instant}};

const EVERY: Duration = Duration::from_secs(8);
const PRODUCTS_EVERY: Duration = Duration::from_secs(600);
/// Pembeli sering mengirim beberapa pesan pendek berturut-turut: ditunggu selesai dulu.
const SETTLE_SECONDS: f64 = 10.0;
/// AI mati selama ini: chatnya dioper ke tim.
const STUCK_SECONDS: f64 = 300.0;
/// Setelah admin membalas, AI diam di chat itu.
const ADMIN_MINUTES: i32 = 60;
/// 9Router dipakai bersama aplikasi lain: setelah gagal, istirahat dulu. Chatnya tetap menunggu.
const AI_REST: Duration = Duration::from_secs(60);
/// Balasan AI per chat per hari. Lebih dari ini biasanya percakapan yang butuh orang.
const MAX_PER_DAY: i64 = 15;
/// Dikirim sekali saat chat dioper, supaya pembeli tahu ditunggu orang.
pub const ACK: &str = "baik bunda, kami bantu cek dulu ya. mohon ditunggu, tim kami akan membalas di chat ini🥰";

enum Client<'a> {
    Shopee(Shopee<'a>),
    Tiktok(Tiktok<'a>),
}
fn client<'a>(st: &'a AppState, m: &'a Market, shop: &'a Shop) -> Option<Client<'a>> {
    match shop.platform.as_str() {
        "shopee" => m.shopee.as_ref().map(|app| Client::Shopee(Shopee { http: &st.http, app, shop })),
        _ => m.tiktok.iter().find(|a| a.0 == shop.app_slot).map(|a| Client::Tiktok(Tiktok { http: &st.http, app: &a.1, shop })),
    }
}
impl Client<'_> {
    async fn conversations(&self, after: Option<&str>) -> Result<(Vec<Conversation>, Option<String>), Problem> {
        match self { Self::Shopee(c) => c.conversations(after).await, Self::Tiktok(c) => c.conversations(after).await }
    }
    async fn messages(&self, v: &Conversation, deep: bool) -> Result<Vec<Message>, Problem> {
        match self { Self::Shopee(c) => c.messages(v).await, Self::Tiktok(c) => c.messages(v, deep).await }
    }
    async fn send(&self, chat: &Target, text: &str) -> Result<String, Problem> {
        match self { Self::Shopee(c) => c.send(&chat.buyer_id, text).await, Self::Tiktok(c) => c.send(&chat.remote_id, text).await }
    }
}
fn channel(shop: &Shop) -> &'static str {
    if shop.platform == "shopee" { "shopee" } else { "tiktok" }
}

/// Samakan percakapan yang berubah. true = ada yang baru.
async fn pull(st: &AppState, c: &Client<'_>, shop: &Shop) -> anyhow::Result<bool> {
    let (mut after, mut any) = (None::<String>, false);
    for _ in 0..4 {
        let (rows, next) = c.conversations(after.as_deref()).await?;
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        let known: HashMap<String, String> = sqlx::query_as::<_, (String, String)>("select remote_id, last_remote from shop_chats where channel = $1 and remote_id = any($2)").bind(channel(shop)).bind(&ids).fetch_all(&st.db).await?.into_iter().collect();
        let changed: Vec<&Conversation> = rows.iter().filter(|r| known.get(&r.id) != Some(&r.last_id)).collect();
        if changed.is_empty() {
            break;
        }
        for v in changed {
            store(&st.db, channel(shop), shop.id, v, &c.messages(v, known.get(&v.id).is_none_or(String::is_empty)).await?).await?;
            if let Client::Shopee(s) = c {
                robots(&st.db, s, v).await?;
            }
            any = true;
        }
        after = next;
        if after.is_none() {
            break;
        }
    }
    Ok(any)
}

/// Chat lama yang diminta diambil ulang (`last_remote` kosong) tetapi sudah terlalu jauh di bawah daftar. Dicicil supaya balasan AI tidak tertahan.
async fn catch_up(db: &PgPool, c: &Client<'_>, shop: &Shop) -> anyhow::Result<()> {
    let old: Vec<(i64, String, String)> = sqlx::query_as("select id, remote_id, buyer_id from shop_chats where channel = $1 and shop_id = $2 and last_remote = '' order by last_at desc, id desc limit 2").bind(channel(shop)).bind(shop.id).fetch_all(db).await?;
    for (id, remote, buyer) in old {
        let mut v = Conversation { id: remote, buyer_id: buyer, user_id: String::new(), name: String::new(), last_id: "-".into(), last_at: Utc::now() };
        match c.messages(&v, true).await {
            Ok(found) => {
                v.last_id = found.last().map_or("-".into(), |m| m.id.clone());
                store(db, channel(shop), shop.id, &v, &found).await?;
                if let Client::Shopee(s) = c {
                    robots(db, s, &v).await?;
                }
            }
            Err(Problem::Expired) => return Ok(()),
            // Percakapan yang tidak lagi diberikan aplikasinya cukup dicoba sekali.
            Err(_) => { sqlx::query("update shop_chats set last_remote = '-' where id = $1").bind(id).execute(db).await?; }
        }
    }
    Ok(())
}
/// Ambil isi obrolan robot yang baru tersimpan nomornya saja.
async fn robots(db: &PgPool, c: &Shopee<'_>, v: &Conversation) -> anyhow::Result<()> {
    let open: Vec<(i64, Jsonb<ShopCard>)> = sqlx::query_as("select m.id, m.card from shop_messages m join shop_chats c on c.id = m.chat_id where c.channel = 'shopee' and c.remote_id = $1 and m.card ? 'ids' order by m.id").bind(&v.id).fetch_all(db).await?;
    for (id, Jsonb(card)) in open {
        let mut inside = c.inside(v, &card.ids).await?;
        let items: Vec<&str> = inside.iter().filter_map(|m| m.item_id.as_deref()).collect();
        let names: HashMap<String, String> = sqlx::query_as::<_, (String, String)>("select item_id, name from shop_products where channel = 'shopee' and item_id = any($1)").bind(&items).fetch_all(db).await?.into_iter().collect();
        for m in &mut inside {
            if let Some(n) = m.item_id.as_ref().and_then(|i| names.get(i)) {
                m.text = format!("[Produk] {n}");
            }
        }
        let (text, card) = card::robot(&card.text, inside);
        sqlx::query("update shop_messages set card = $2, text = $3 where id = $1").bind(id).bind(Jsonb(card)).bind(text).execute(db).await?;
    }
    Ok(())
}

pub async fn store(db: &PgPool, channel: &str, shop: i32, v: &Conversation, found: &[Message]) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    let chat: i64 = sqlx::query_scalar("insert into shop_chats as c (channel, shop_id, remote_id, buyer_id, name, last_at, user_id) values ($1, $2, $3, $4, $5, $6, nullif($7, ''))
        on conflict (channel, remote_id) do update set name = case when excluded.name = '' then c.name else excluded.name end, user_id = coalesce(excluded.user_id, c.user_id) returning id")
        .bind(channel).bind(shop).bind(&v.id).bind(&v.buyer_id).bind(&v.name).bind(v.last_at).bind(&v.user_id).fetch_one(&mut *tx).await?;
    if !v.user_id.is_empty() {
        crate::erp::name_tiktok(&mut tx, std::slice::from_ref(&v.user_id)).await?;
    }
    let by: Vec<&str> = found.iter().map(|m| match m.from { From::Buyer => "customer", From::System => "system", From::Shop => "admin" }).collect();
    // Pesan toko yang id-nya tercatat di ai_replies adalah tulisan AI, sisanya tulisan admin di aplikasinya.
    let added: Vec<(String, DateTime<Utc>)> = sqlx::query_as("insert into shop_messages (chat_id, remote_id, by, kind, text, item_id, at, media, card)
        select $1, t.id, case when t.by = 'admin' and exists (select 1 from ai_replies r where r.remote_id = t.id) then 'ai' else t.by end, t.kind,
            case when t.item is null then t.text else t.text || coalesce(' ' || (select p.name from shop_products p where p.channel = $2 and p.item_id = t.item), '') end, t.item, t.at, t.media, t.card
        from unnest($3::text[], $4::text[], $5::text[], $6::text[], $7::text[], $8::timestamptz[], $9::text[], $10::jsonb[]) t (id, by, kind, text, item, at, media, card) order by t.at
        on conflict (chat_id, remote_id) do nothing returning by, at")
        .bind(chat).bind(channel).bind(found.iter().map(|m| m.id.as_str()).collect::<Vec<_>>()).bind(by).bind(found.iter().map(|m| m.kind.as_str()).collect::<Vec<_>>())
        .bind(found.iter().map(|m| m.text.as_str()).collect::<Vec<_>>()).bind(found.iter().map(|m| m.item_id.as_deref()).collect::<Vec<_>>()).bind(found.iter().map(|m| m.at).collect::<Vec<_>>()).bind(found.iter().map(|m| m.media.as_deref()).collect::<Vec<_>>()).bind(found.iter().map(|m| m.card.as_ref().map(Jsonb)).collect::<Vec<_>>()).fetch_all(&mut *tx).await?;
    // Pesan khusus yang tersimpan sebelum isinya ikut dicatat.
    let cards: Vec<&Message> = found.iter().filter(|m| m.card.is_some()).collect();
    if !cards.is_empty() {
        sqlx::query("update shop_messages m set media = coalesce(m.media, t.media), card = t.card, text = case when m.text like '[Pesan khusus%' or m.text = '[Voucher]' then t.text else m.text end
            from unnest($2::text[], $3::text[], $4::jsonb[], $5::text[]) t (id, media, card, text) where m.chat_id = $1 and m.remote_id = t.id and m.card is null")
            .bind(chat).bind(cards.iter().map(|m| m.id.as_str()).collect::<Vec<_>>()).bind(cards.iter().map(|m| m.media.as_deref()).collect::<Vec<_>>())
            .bind(cards.iter().map(|m| m.card.as_ref().map(Jsonb)).collect::<Vec<_>>()).bind(cards.iter().map(|m| m.text.as_str()).collect::<Vec<_>>()).execute(&mut *tx).await?;
    }
    settle(&mut tx, chat).await?;
    sqlx::query("update shop_chats set last_remote = $2 where id = $1").bind(chat).bind(&v.last_id).execute(&mut *tx).await?;
    // Admin membalas dari aplikasinya: AI diam dulu, dan urusan yang dioper dianggap sudah ditangani.
    if let Some(at) = added.iter().filter(|a| a.0 == "admin").map(|a| a.1).max() {
        sqlx::query("update shop_chats set handoff = case when $2 >= coalesce(customer_at, $2) then null else handoff end, paused_until = greatest(paused_until, $2 + make_interval(mins => $3)) where id = $1").bind(chat).bind(at).bind(ADMIN_MINUTES).execute(&mut *tx).await?;
    }
    tx.commit().await
}
/// Ringkasan chat dari pesannya. Balasan otomatis aplikasinya tidak dihitung sebagai jawaban.
async fn settle(tx: &mut sqlx::PgConnection, chat: i64) -> sqlx::Result<()> {
    sqlx::query("update shop_chats c set last_by = m.by, snippet = left(regexp_replace(m.text, '\\s+', ' ', 'g'), 140), last_at = m.at,
            customer_at = (select max(at) from shop_messages where chat_id = c.id and by = 'customer')
        from (select by, text, at from shop_messages where chat_id = $1 order by by = 'system', at desc, id desc limit 1) m where c.id = $1").bind(chat).execute(tx).await.map(|_| ())
}

// ---------------------------------------------------------------------------
// Produk

pub async fn save_items(db: &PgPool, shop: i32, items: &[Item]) -> sqlx::Result<()> {
    let mut renamed = false;
    for i in items {
        renamed |= sqlx::query_scalar::<_, bool>("insert into shop_products (channel, item_id, shop_id, name, description, price, stock, models, url, active, remote_updated, image, original) values ('shopee', $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            on conflict (channel, item_id) do update set name = excluded.name, description = excluded.description, price = excluded.price, stock = excluded.stock, models = excluded.models, url = excluded.url, active = excluded.active, remote_updated = excluded.remote_updated, image = excluded.image, original = excluded.original, synced_at = now()
            returning old.name is distinct from new.name or old.active is distinct from new.active")
            .bind(&i.id).bind(shop).bind(&i.name).bind(&i.description).bind(i.price).bind(i.stock).bind(Jsonb(&i.models)).bind(&i.url).bind(i.active).bind(i.updated).bind(&i.image).bind(i.original).fetch_one(db).await?;
    }
    if renamed { forget_twins(db).await } else { Ok(()) }
}
/// Produk baru dan yang berubah diambil lengkap; yang tidak lagi tayang dimatikan. `full`: semua diambil ulang, karena stok bisa berubah tanpa tanda.
async fn shopee_products(st: &AppState, c: &Shopee<'_>, full: bool) -> anyhow::Result<()> {
    let list = c.item_list().await?;
    if list.is_empty() {
        return Ok(());
    }
    let known: HashMap<String, i64> = sqlx::query_as::<_, (String, i64)>("select item_id, remote_updated from shop_products where channel = 'shopee' and active").fetch_all(&st.db).await?.into_iter().collect();
    let wanted: Vec<String> = list.iter().filter(|(id, at)| full || known.get(id) != Some(at)).map(|(id, _)| id.clone()).collect();
    for ids in wanted.chunks(50) {
        save_items(&st.db, c.shop.id, &c.items(ids).await?).await?;
    }
    let gone = sqlx::query("update shop_products set active = false where channel = 'shopee' and active and item_id <> all($1)").bind(list.iter().map(|l| l.0.as_str()).collect::<Vec<_>>()).execute(&st.db).await?;
    if gone.rows_affected() > 0 {
        forget_twins(&st.db).await?;
    }
    Ok(())
}
/// Harga dan stok TikTok dari yang sudah ditarik ERP. Deskripsinya dari produk Shopee yang namanya paling mirip.
async fn tiktok_products(st: &AppState, erp: &PgPool) -> anyhow::Result<()> {
    type Row = (String, i32, String, i64, i32, Jsonb<Vec<super::shopee::Model>>);
    let rows: Vec<Row> = sqlx::query_as("select p.item_id, min(p.shop_id), min(p.name), min(p.price)::bigint, least(sum(p.stock), 1000000)::int,
            case when count(*) > 1 then jsonb_agg(jsonb_build_object('name', coalesce(p.variant, ''), 'price', p.price::bigint, 'stock', p.stock) order by p.price) else '[]' end
        from marketplace_products p join crm_toko t on t.id = p.shop_id and t.platform = 'tiktok' where p.status = 'ACTIVATE' group by p.item_id").fetch_all(erp).await?;
    if rows.is_empty() {
        return Ok(());
    }
    let mut tx = st.db.begin().await?;
    let ids: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    sqlx::query("insert into shop_products (channel, item_id, shop_id, name, price, stock, models)
            select 'tiktok', * from unnest($1::text[], $2::int[], $3::text[], $4::bigint[], $5::int[], $6::jsonb[])
        on conflict (channel, item_id) do update set name = excluded.name, price = excluded.price, stock = excluded.stock, models = excluded.models, active = true, synced_at = now(),
            twin = case when shop_products.name = excluded.name then shop_products.twin end, image = case when shop_products.name = excluded.name then shop_products.image else '' end")
        .bind(&ids).bind(rows.iter().map(|r| r.1).collect::<Vec<_>>()).bind(rows.iter().map(|r| r.2.as_str()).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.3).collect::<Vec<_>>()).bind(rows.iter().map(|r| r.4).collect::<Vec<_>>()).bind(rows.iter().map(|r| &r.5).collect::<Vec<_>>()).execute(&mut *tx).await?;
    sqlx::query("update shop_products set active = false where channel = 'tiktok' and active and item_id <> all($1)").bind(&ids).execute(&mut *tx).await?;
    describe(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}
/// Foto produk TikTok diminta satu per satu, jadi dicicil: yang pernah muncul di chat dulu. "-" = tidak ada fotonya.
async fn tiktok_images(db: &PgPool, c: &Tiktok<'_>) -> sqlx::Result<()> {
    let open: Vec<String> = sqlx::query_scalar("select p.item_id from shop_products p where p.channel = 'tiktok' and p.shop_id = $1 and p.active and p.image = ''
        order by exists (select 1 from shop_messages m where m.item_id = p.item_id) desc, p.stock <= 0, p.item_id limit 3").bind(c.shop.id).fetch_all(db).await?;
    for (id, r) in open.iter().zip(futures_util::future::join_all(open.iter().map(|i| c.image(i))).await) {
        // Gangguan sesaat dicoba lagi di putaran berikutnya hanya bila tokennya yang bermasalah.
        if r == Err(Problem::Expired) {
            break;
        }
        sqlx::query("update shop_products set image = $2 where channel = 'tiktok' and item_id = $1").bind(id).bind(r.ok().flatten().unwrap_or_else(|| "-".into())).execute(db).await?;
    }
    Ok(())
}
/// Padanannya hanya dicari untuk produk yang belum punya. Deskripsinya sendiri selalu mengikuti Shopee.
pub async fn describe(tx: &mut sqlx::PgConnection) -> sqlx::Result<()> {
    let open: Vec<(String, String)> = sqlx::query_as("select item_id, name from shop_products where channel = 'tiktok' and active and twin is null").fetch_all(&mut *tx).await?;
    if !open.is_empty() {
        let known: Vec<(String, String)> = sqlx::query_as("select item_id, name from shop_products where channel = 'shopee' and active order by item_id").fetch_all(&mut *tx).await?;
        let found = twin::find(&open.iter().map(|o| o.1.clone()).collect::<Vec<_>>(), &known.iter().map(|k| k.1.clone()).collect::<Vec<_>>());
        let twins: Vec<&str> = found.iter().map(|f| f.map_or("", |i| known[i].0.as_str())).collect();
        sqlx::query("update shop_products t set twin = f.twin from unnest($1::text[], $2::text[]) f (id, twin) where t.channel = 'tiktok' and t.item_id = f.id").bind(open.iter().map(|o| o.0.as_str()).collect::<Vec<_>>()).bind(twins).execute(&mut *tx).await?;
    }
    sqlx::query("update shop_products t set description = coalesce(s.description, '')
        from shop_products o left join shop_products s on s.channel = 'shopee' and s.item_id = o.twin
        where o.channel = 'tiktok' and o.active and t.channel = o.channel and t.item_id = o.item_id and t.description <> coalesce(s.description, '')").execute(&mut *tx).await?;
    Ok(())
}
/// Ada nama Shopee yang baru, berganti, atau hilang: padanan produk TikTok dicari ulang.
async fn forget_twins(db: &PgPool) -> sqlx::Result<()> {
    sqlx::query("update shop_products set twin = null where channel = 'tiktok' and twin is not null").execute(db).await.map(|_| ())
}
/// Produk satu toko. Toko TikTok lebih dari satu, dan harga barang yang sama bisa berbeda. Tanpa `shop`: toko dengan produk terbanyak.
pub async fn catalog(db: &PgPool, channel: &str, shop: Option<i32>) -> sqlx::Result<Vec<Product>> {
    sqlx::query_as("select item_id, name, description, price, original, stock, models, url from shop_products where channel = $1 and active and shop_id = coalesce($2, (select shop_id from shop_products where channel = $1 and active group by shop_id order by count(*) desc, shop_id limit 1)) order by name, item_id").bind(channel).bind(shop).fetch_all(db).await
}

pub async fn notes(db: &PgPool) -> sqlx::Result<Vec<(String, String)>> {
    sqlx::query_as("select topic, body from ai_notes where scope in ('all', 'shop') order by id").fetch_all(db).await
}

// ---------------------------------------------------------------------------
// Membalas

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Target {
    pub id: i64,
    pub channel: String,
    pub shop_id: i32,
    pub remote_id: String,
    pub buyer_id: String,
    pub name: String,
}
const TARGET: &str = "c.id, c.channel, c.shop_id, c.remote_id, c.buyer_id, c.name";

pub async fn mode(db: &PgPool, channel: &str) -> sqlx::Result<String> {
    sqlx::query_scalar::<_, Option<String>>("select value ->> $1 from settings where key = 'shop_ai'").bind(channel).fetch_optional(db).await.map(|m| m.flatten().unwrap_or_else(|| "off".into()))
}

/// Semua yang perlu diketahui AI tentang chat ini. Id = pesan pembeli terakhir yang belum dijawab.
/// Tombol dan pemberitahuan: ditampilkan ke tim, tetapi bukan sesuatu yang perlu dijawab.
const QUIET: &[&str] = &["faq_liveagent", "crm_order_rate", "notification", "allocated_service", "other", "voucher", "out_of_stock_reminder_card", "logistics_card"];
/// `until`: percakapan dibaca sampai saat itu saja, untuk menguji ulang percakapan lama.
pub async fn context(db: &PgPool, erp: Option<&PgPool>, t: &Target, until: Option<DateTime<Utc>>) -> sqlx::Result<(Context, i64)> {
    type Row = (i64, String, String, String, Option<String>, DateTime<Utc>);
    let mut rows: Vec<Row> = sqlx::query_as("select id, by, kind, case when seen is null then text else regexp_replace(text, '^\\[Foto\\]', '') || seen end, item_id, at from shop_messages where chat_id = $1 and at <= coalesce($2, 'infinity') order by at desc, id desc limit 90").bind(t.id).bind(until).fetch_all(db).await?;
    rows.reverse();
    let last = rows.iter().rfind(|r| r.1 == "customer").map_or(0, |r| r.0);
    // Tombol dan kartu Shopee tanpa isi hanya menghabiskan ingatan.
    rows.retain(|r| !QUIET.contains(&r.2.as_str()) && !r.3.starts_with("[Pesan khusus") && !r.3.starts_with("[Disambungkan") && !(r.1 == "system" && r.3.starts_with('[')));
    // Belum dijawab: pesan pembeli sejak balasan toko terakhir. Yang sudah lewat sehari dari pesan terbarunya hanya jadi riwayat.
    let newest = rows.last().map(|r| r.5).unwrap_or_default();
    let from = rows.iter().rposition(|r| r.1 == "ai" || r.1 == "admin").map_or(0, |i| i + 1);
    let from = from + rows[from..].iter().take_while(|r| newest - r.5 > chrono::Duration::hours(24)).count();
    let open: Vec<&Row> = rows[from..].iter().filter(|r| r.1 == "customer").collect();
    let question = open.iter().map(|r| r.3.as_str()).collect::<Vec<_>>().join("\n");
    let before = rows[..from].iter().rev().filter(|r| r.1 == "customer").take(2).map(|r| r.3.as_str()).collect::<Vec<_>>().join(" ");
    // Nomor pesanan yang dikirim pembeli di chat.
    let mut numbers: Vec<String> = rows.iter().filter_map(|r| Some(r.3.strip_prefix("[Pesanan ")?.split(']').next()?.trim().to_string())).collect();
    let mut orders: Vec<(String, i64)> = sqlx::query_as("select to_char(o.ordered_at at time zone 'Asia/Jakarta', 'YYYY-MM-DD') || ', status ' || coalesce(o.status, 'tidak diketahui') || coalesce(', kurir ' || nullif(o.courier, ''), '') || coalesce(', resi ' || nullif(o.tracking, ''), '') || ': ' || coalesce(left(o.summary, 220), ''), o.total
        from orders o where o.id in (select x.id from orders x join customers c on c.id = x.customer_id where c.username = $1 and $2 = 'shopee' union all select x.id from orders x where x.channel = $2 and $2 = 'shopee' and x.order_no = any($3))
        order by o.ordered_at desc, o.id desc limit 4").bind(&t.name).bind(&t.channel).bind(&numbers).fetch_all(db).await?;
    if t.channel == "tiktok" {
        // Ditambah pesanan terbaru orang ini, walau nomornya tidak ia sebut. Keadaannya dibaca dari ERP, yang membedakan "sudah sampai" dari "sedang dikirim".
        let own: Vec<String> = sqlx::query_scalar("select o.order_no from shop_chats h join customers c on c.tiktok_id = h.user_id join orders o on o.customer_id = c.id where h.id = $1 order by o.ordered_at desc, o.id desc limit 4").bind(t.id).fetch_all(db).await?;
        numbers.extend(own);
        numbers.sort();
        numbers.dedup();
        orders.extend(card::tiktok_orders(erp, &numbers).await.into_iter().take(4).map(|(no, day, o)| {
            let state = match o.status.as_str() { "unpaid" => "belum dibayar", "paid" => "sudah dibayar, sedang disiapkan toko", "packed" => "sudah dikemas, menunggu diambil kurir", "shipped" => "sedang dikirim kurir", "delivered" => "sudah sampai", "completed" => "selesai", "cancelled" => "dibatalkan", _ => "tidak diketahui" };
            (format!("{day}, nomor {no}, status {state}: {}", o.summary), o.total)
        }));
    }
    let c = Context {
        examples: answered(db, t, &question, &before).await?,
        asked_at: until.unwrap_or_else(Utc::now),
        question,
        photo: open.iter().any(|r| r.2 == "video" || r.3.contains("\nPembeli: [Foto]") || r.2.starts_with("image") && r.3.starts_with("[Foto]")),
        cards: rows.iter().filter_map(|r| r.4.clone()).collect(),
        history: rows[..from].iter().map(|r| brain::Said { by: r.1.clone(), text: r.3.clone(), at: r.5 }).collect(),
        products: catalog(db, &t.channel, Some(t.shop_id)).await?,
        orders,
        notes: notes(db).await?,
        app: if t.channel == "shopee" { "Shopee" } else { "TikTok Shop" }, shop: String::new(),
    };
    Ok((c, last))
}
/// Jawaban admin yang terbaru untuk pertanyaan serupa dari pembeli lain. Dari sini AI belajar gaya dan kebiasaan toko, tanpa perlu ditulis siapa pun.
async fn answered(db: &PgPool, t: &Target, question: &str, before: &str) -> sqlx::Result<Vec<(String, String)>> {
    let mut words = brain::words(question);
    if words.len() < 2 {
        words.extend(brain::words(before));
    }
    words.truncate(24);
    if words.is_empty() {
        return Ok(vec![]);
    }
    sqlx::query_as("with asked as materialized (
            select m.id, m.chat_id, m.at, m.text, ts_rank(to_tsvector('simple', m.text), to_tsquery('simple', $1), 1) as near from (
                select id, chat_id, at, text from shop_messages where by = 'customer' and kind = 'text' and to_tsvector('simple', text) @@ to_tsquery('simple', $1) and chat_id <> $2 order by id desc limit 1500) m
            order by near desc, m.id desc limit 40),
        pairs as (
            select a.near, a.id, a.text, r.text as reply from asked a cross join lateral (
                select string_agg(x.text, ' / ' order by x.at, x.id) as text from (
                    select s.text, s.at, s.id from shop_messages s where s.chat_id = a.chat_id and s.by = 'admin' and s.kind in ('text', 'item') and s.at >= a.at
                        and s.at < coalesce((select min(n.at) from shop_messages n where n.chat_id = a.chat_id and n.by = 'customer' and n.at > (select min(f.at) from shop_messages f where f.chat_id = a.chat_id and f.by = 'admin' and f.at >= a.at)), 'infinity')
                        and s.at < a.at + interval '2 days' order by s.at, s.id limit 4) x) r
            where r.text is not null and r.text not like '%ada yang bisa kami bantu%' and r.text !~* '(shopee|tik ?tok|tokopedia|toko (oren|orange|hitam|hijau)|whatsapp|hub no)'),
        best as (select distinct on (left(reply, 60)) near, id, text, reply from pairs order by left(reply, 60), near desc, id desc)
        select regexp_replace(left(text, 240), '[0-9]{6,}', '…', 'g'), regexp_replace(left(reply, 600), '[0-9]{6,}', '…', 'g') from best order by near desc, id desc limit 7")
        .bind(words.join(" | ")).bind(t.id).fetch_all(db).await
}

struct Log<'a> {
    action: &'a str,
    text: &'a str,
    reason: &'a str,
    remote: Option<&'a str>,
}
async fn log(db: &PgPool, chat: i64, question: i64, l: Log<'_>, d: Option<&brain::Decision>) -> sqlx::Result<()> {
    sqlx::query("insert into ai_replies (chat_id, question_id, action, text, reason, remote_id, model, ms, tokens) values ($1, $2, $3, $4, $5, $6, $7, $8, $9)")
        .bind(chat).bind(question).bind(l.action).bind(l.text).bind(l.reason).bind(l.remote).bind(d.map_or("", |d| &d.model)).bind(d.map_or(0, |d| d.ms)).bind(d.map_or(0, |d| d.tokens)).execute(db).await.map(|_| ())
}
/// Catat pesan yang baru terkirim, supaya langsung tampil dan tidak disangka tulisan admin saat disalin lagi.
pub async fn record(db: &PgPool, chat: i64, remote: &str, by: &str, text: &str) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("insert into shop_messages (chat_id, remote_id, by, text, at) values ($1, $2, $3, $4, now()) on conflict (chat_id, remote_id) do update set by = excluded.by").bind(chat).bind(remote).bind(by).bind(text).execute(&mut *tx).await?;
    settle(&mut tx, chat).await?;
    tx.commit().await
}

/// Harga dan stok terbaru dari Shopee untuk produk yang akan disebut. Gagal = memakai yang tersimpan, umurnya paling lama 10 menit.
async fn fresh(st: &AppState, c: &Client<'_>, shop: &Shop, ctx: &mut Context, ids: &[String]) {
    let (Client::Shopee(s), false) = (c, ids.is_empty()) else { return };
    let Ok(items) = s.items(&ids[..ids.len().min(10)]).await else { return };
    let _ = save_items(&st.db, shop.id, &items).await;
    for i in items {
        if !i.active {
            ctx.products.retain(|p| p.item_id != i.id);
        } else if let Some(p) = ctx.products.iter_mut().find(|p| p.item_id == i.id) {
            *p = Product { item_id: i.id, name: i.name, description: i.description, price: i.price, original: i.original, stock: i.stock, models: i.models, url: i.url };
        }
    }
}

/// Baca foto pembeli yang belum pernah dibaca. Hasilnya sebab dioper ke tim, bila ada. Foto yang gagal dibaca dibiarkan: pesannya dioper seperti biasa.
pub async fn look(db: &PgPool, http: &reqwest::Client, ai: &Ai, chat: i64, own: &str, until: Option<DateTime<Utc>>) -> sqlx::Result<Option<String>> {
    let photos: Vec<(i64, String)> = sqlx::query_as("select id, media from shop_messages where chat_id = $1 and by = 'customer' and kind like 'image%' and media is not null and seen is null
        and at <= coalesce($2, 'infinity') and at > (select max(at) from shop_messages where chat_id = $1 and at <= coalesce($2, 'infinity')) - interval '1 day' order by at desc, id desc limit 6").bind(chat).bind(until).fetch_all(db).await?;
    // Dua sekaligus: beberapa foto berbarengan mudah ditolak penyedia AI.
    let mut human = None;
    for pair in photos.chunks(2) {
        for (id, r) in futures_util::future::join_all(pair.iter().map(|(id, url)| async move { (*id, vision::look(http, ai, url, own).await) })).await {
            match r {
                Ok(s) => {
                    sqlx::query("update shop_messages set seen = $2 where id = $1").bind(id).bind(&s.text).execute(db).await?;
                    human = human.or(s.human);
                }
                Err(e) => tracing::warn!("foto di pesan {id}: {e}"),
            }
        }
    }
    Ok(human)
}
async fn answer(st: &AppState, ai: &Ai, c: &Client<'_>, shop: &Shop, t: &Target, auto: bool) -> anyhow::Result<()> {
    let own = match c { Client::Shopee(s) => s.app.base.as_str(), Client::Tiktok(s) => s.app.base.as_str() };
    let alarm = look(&st.db, &st.http, ai, t.id, own, None).await?;
    let (mut ctx, question) = context(&st.db, st.erp.as_ref(), t, None).await?;
    ctx.shop = shop.name.clone();
    if question == 0 {
        return Ok(());
    }
    if ctx.question.is_empty() {
        return Ok(log(&st.db, t.id, question, Log { action: "stale", text: "", reason: "Hanya tombol Shopee", remote: None }, None).await?);
    }
    let sent: i64 = sqlx::query_scalar("select count(*) from ai_replies where chat_id = $1 and action = 'sent' and created_at > now() - interval '1 day'").bind(t.id).fetch_one(&st.db).await?;
    let cards = ctx.cards.clone();
    fresh(st, c, shop, &mut ctx, &cards).await;
    let mut d = brain::decide(&st.http, ai, &ctx).await.map_err(anyhow::Error::msg)?;
    // Produk yang akhirnya disebut dicek lagi langsung ke toko: harga bisa berubah semenit yang lalu.
    if let Outcome::Reply(text) = &d.outcome {
        let about = d.about.clone();
        fresh(st, c, shop, &mut ctx, &about).await;
        let now: Vec<&Product> = ctx.products.iter().filter(|p| about.contains(&p.item_id)).collect();
        if now.len() < about.len() || !ctx.check(text, &now).is_empty() {
            d = brain::decide(&st.http, ai, &ctx).await.map_err(anyhow::Error::msg)?;
        }
    }
    if let Some(why) = alarm {
        d.outcome = Outcome::Human(format!("Foto pembeli: {why}"));
    }
    if sent >= MAX_PER_DAY {
        d.outcome = Outcome::Human("Percakapan hari ini sudah panjang".into());
    }
    match &d.outcome {
        Outcome::Ignore => log(&st.db, t.id, question, Log { action: "stale", text: "", reason: "Tidak perlu dijawab", remote: None }, Some(&d)).await?,
        Outcome::Human(why) => hand_over(st, c, t, question, why, &d, auto).await?,
        Outcome::Reply(text) if auto => send(st, c, t, question, text, &d).await?,
        Outcome::Reply(text) => log(&st.db, t.id, question, Log { action: "draft", text, reason: "", remote: None }, Some(&d)).await?,
    }
    st.tell("chat");
    Ok(())
}
/// Kirim bila keadaannya masih sama: tidak ada pesan baru, dan admin belum menjawab atau mengambil alih.
/// Oper ke tim. Pembeli dikabari sekali dalam 12 jam.
async fn hand_over(st: &AppState, c: &Client<'_>, t: &Target, question: i64, why: &str, d: &brain::Decision, auto: bool) -> anyhow::Result<()> {
    sqlx::query("update shop_chats set handoff = $2 where id = $1").bind(t.id).bind(why).execute(&st.db).await?;
    log(&st.db, t.id, question, Log { action: "handoff", text: "", reason: why, remote: None }, Some(d)).await?;
    let told: bool = sqlx::query_scalar("select exists (select 1 from ai_replies where chat_id = $1 and action = 'sent' and text = $2 and created_at > now() - interval '12 hours')").bind(t.id).bind(ACK).fetch_one(&st.db).await?;
    if auto && !told {
        send(st, c, t, question, ACK, d).await?;
    }
    Ok(())
}
/// AI sedang mati: yang sudah menunggu lama dioper ke tim, supaya pembeli tidak didiamkan.
async fn rescue(st: &AppState, c: &Client<'_>, shop: &Shop, auto: bool) -> anyhow::Result<()> {
    for t in due(&st.db, channel(shop), shop.id, STUCK_SECONDS).await? {
        let question = context(&st.db, st.erp.as_ref(), &t, None).await?.1;
        let d = brain::Decision { outcome: Outcome::Ignore, about: vec![], model: String::new(), ms: 0, tokens: 0 };
        hand_over(st, c, &t, question, "AI sedang tidak bisa dipakai", &d, auto).await?;
        st.tell("chat");
    }
    Ok(())
}
async fn send(st: &AppState, c: &Client<'_>, t: &Target, question: i64, text: &str, d: &brain::Decision) -> anyhow::Result<()> {
    let v = Conversation { id: t.remote_id.clone(), buyer_id: t.buyer_id.clone(), user_id: String::new(), name: String::new(), last_id: String::new(), last_at: Utc::now() };
    store(&st.db, &t.channel, t.shop_id, &v, &c.messages(&v, false).await?).await?;
    let same: bool = sqlx::query_scalar("select last_by = 'customer' and coalesce(paused_until < now(), true) and (select max(id) from shop_messages where chat_id = c.id and by = 'customer') = $2 from shop_chats c where id = $1").bind(t.id).bind(question).fetch_one(&st.db).await?;
    if !same || mode(&st.db, &t.channel).await? != "auto" {
        return Ok(log(&st.db, t.id, question, Log { action: "stale", text, reason: "Ada pesan baru atau admin sudah menjawab", remote: None }, Some(d)).await?);
    }
    match c.send(t, text).await {
        Ok(remote) => {
            log(&st.db, t.id, question, Log { action: "sent", text, reason: "", remote: Some(&remote) }, Some(d)).await?;
            record(&st.db, t.id, &remote, "ai", text).await?;
        }
        Err(e) => {
            log(&st.db, t.id, question, Log { action: "failed", text, reason: &e.to_string(), remote: None }, Some(d)).await?;
            sqlx::query("update shop_chats set handoff = $2 where id = $1").bind(t.id).bind(format!("Balasan AI tidak terkirim. {e}")).execute(&st.db).await?;
        }
    }
    Ok(())
}

/// Chat yang menunggu jawaban AI. Hanya yang masuk sesudah AI dinyalakan, jadi antrean lama tidak tiba-tiba dibalas.
/// Diberi kelonggaran 5 detik, karena waktu pesan dari toko dibulatkan ke bawah.
async fn due(db: &PgPool, channel: &str, shop: i32, waited: f64) -> sqlx::Result<Vec<Target>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("select {TARGET} from shop_chats c where c.channel = $1 and c.shop_id = $2 and c.last_by = 'customer' and c.handoff is null and coalesce(c.paused_until < now(), true)
            and c.customer_at < now() - make_interval(secs => $3) and c.customer_at > greatest(now() - interval '6 hours', (select (value ->> ($1 || '_since'))::timestamptz - interval '5 seconds' from settings where key = 'shop_ai'))
            and not exists (select 1 from ai_replies r where r.chat_id = c.id and r.question_id = (select max(m.id) from shop_messages m where m.chat_id = c.id and m.by = 'customer'))
        order by c.customer_at, c.id limit 5"))).bind(channel).bind(shop).bind(waited).fetch_all(db).await
}

/// Balasan admin dari CRM.
pub async fn reply(st: &AppState, t: &Target, text: &str) -> Result<(), Problem> {
    let other = |e: sqlx::Error| { tracing::error!("chat toko: {e}"); Problem::Other("Balasan belum bisa dicatat. Lihat di aplikasinya sebelum mengirim ulang.".into()) };
    let (Some(m), Some(erp)) = (&st.cfg.market, &st.erp) else { return Err(Problem::Other("Toko belum tersambung ke CRM.".into())) };
    let all = shops(erp, &m.erp_key).await.map_err(|_| Problem::Other("ERP tidak menjawab, jadi balasan belum terkirim.".into()))?;
    let shop = all.iter().find(|s| s.id == t.shop_id).ok_or_else(|| Problem::Other("Toko ini sudah tidak tersambung di ERP.".into()))?;
    let c = client(st, m, shop).ok_or_else(|| Problem::Other("Kunci aplikasi toko ini belum dipasang.".into()))?;
    let remote = c.send(t, text).await?;
    record(&st.db, t.id, &remote, "admin", text).await.map_err(other)?;
    sqlx::query("update shop_chats set handoff = null, paused_until = greatest(paused_until, now() + make_interval(mins => $2)) where id = $1").bind(t.id).bind(ADMIN_MINUTES).execute(&st.db).await.map_err(other)?;
    st.tell("chat");
    Ok(())
}
pub async fn target(db: &PgPool, id: i64) -> sqlx::Result<Target> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("select {TARGET} from shop_chats c where c.id = $1"))).bind(id).fetch_one(db).await
}

/// Yang diingat pekerja antar putaran.
#[derive(Default)]
pub struct Memory {
    /// Kapan produk tiap toko terakhir disalin, dan putaran ke berapa.
    products: HashMap<i32, (Instant, u32)>,
    denied: HashMap<i32, Instant>,
    /// Kapan AI terakhir gagal menjawab, dan sebabnya.
    ai_failed: Option<(Instant, String)>,
}
pub async fn worker(st: AppState) {
    let mut memory = Memory::default();
    while st.cfg.market.is_some() && st.erp.is_some() {
        if let Err(e) = round(&st, &mut memory).await {
            tracing::warn!("toko di ERP: {e:#}");
        }
        tokio::time::sleep(EVERY).await;
    }
}

/// Satu putaran: salin produk dan chat tiap toko, lalu jawab yang menunggu.
pub async fn round(st: &AppState, memory: &mut Memory) -> anyhow::Result<()> {
    let (Some(m), Some(erp)) = (&st.cfg.market, &st.erp) else { return Ok(()) };
    let list = shops(erp, &m.erp_key).await?;
    let mut problems: HashMap<&'static str, String> = HashMap::new();
    let mut tiktok_done = false; // sekali tarik sudah mencakup semua toko TikTok
    for shop in &list {
        let Some(c) = client(st, m, shop) else { continue };
        let last = memory.products.get(&shop.id).copied();
        if last.is_none_or(|l| l.0.elapsed() > PRODUCTS_EVERY) {
            let round = last.map_or(0, |l| l.1 + 1);
            let done = match &c { Client::Shopee(s) => shopee_products(st, s, round % 3 == 0).await, Client::Tiktok(_) if tiktok_done => Ok(()), Client::Tiktok(_) => { tiktok_done = true; tiktok_products(st, erp).await } };
            if let Err(e) = done {
                tracing::warn!("produk {}: {e:#}", shop.name);
            }
            memory.products.insert(shop.id, (Instant::now(), round));
        }
        // Toko tanpa izin chat cukup ditanya sesekali: izinnya baru berlaku setelah disambungkan ulang di ERP.
        if memory.denied.get(&shop.id).is_some_and(|t| t.elapsed() < PRODUCTS_EVERY) {
            problems.insert(channel(shop), Problem::NoPermission.to_string());
            continue;
        }
        match pull(st, &c, shop).await {
            Ok(true) => st.tell("chat"),
            Ok(false) => {}
            Err(e) => {
                let known = e.downcast_ref::<Problem>();
                if known == Some(&Problem::NoPermission) {
                    memory.denied.insert(shop.id, Instant::now());
                } else {
                    tracing::warn!("chat {}: {e:#}", shop.name);
                }
                problems.insert(channel(shop), known.map_or_else(|| "Chat terbaru belum bisa disimpan.".into(), Problem::to_string));
                continue;
            }
        }
        if let Err(e) = catch_up(&st.db, &c, shop).await {
            tracing::warn!("chat lama {}: {e:#}", shop.name);
        }
        if let Client::Tiktok(t) = &c
            && let Err(e) = tiktok_images(&st.db, t).await
        {
            tracing::warn!("foto produk {}: {e}", shop.name);
        }
        let Some(ai) = &st.cfg.ai else { continue };
        let mode = mode(&st.db, channel(shop)).await?;
        if mode == "off" {
            continue;
        }
        if let Some((_, why)) = memory.ai_failed.as_ref().filter(|f| f.0.elapsed() < AI_REST) {
            problems.insert(channel(shop), why.clone());
            rescue(st, &c, shop, mode == "auto").await?;
            continue;
        }
        memory.ai_failed = None;
        for t in due(&st.db, channel(shop), shop.id, SETTLE_SECONDS).await? {
            if let Err(e) = answer(st, ai, &c, shop, &t, mode == "auto").await {
                tracing::warn!("AI di chat {}: {e:#}", t.id);
                let why = format!("AI belum bisa menjawab. {e}");
                memory.ai_failed = Some((Instant::now(), why.clone()));
                problems.insert(channel(shop), why);
                break;
            }
        }
    }
    *st.market.lock().unwrap() = Some((list.iter().map(channel).collect(), problems));
    Ok(())
}
