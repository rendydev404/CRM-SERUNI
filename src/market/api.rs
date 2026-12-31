//! Layar Chat untuk Shopee dan TikTok, serta halaman Pengetahuan AI.
use super::{Problem, brain::{self, Context, Outcome}, card::{self, CardOrder, ShopCard}, sync::{self, Target}};
use crate::{auth::{Admin, User}, chat::{self, ChatAiInput, ChatCustomer, ReplyInput}, customers::like, error::{ApiResult, AppError, Fields}, state::AppState};
use axum::{Json, Router, extract::{Path, Query, State}, http::StatusCode, routing::{get, post, put}};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, QueryBuilder, types::Json as Jsonb};
use std::collections::HashMap;
use ts_rs::TS;

const TAKE_OVER_HOURS: i32 = 24;
/// Belum dijawab, atau AI mengopernya ke tim. Yang lebih lama dari seminggu tidak lagi dihitung.
const WAITING: &str = "c.customer_at > now() - interval '7 days' and (c.handoff is not null or c.last_by = 'customer' and c.customer_at < now() - interval '2 minutes')";

impl From<Problem> for AppError {
    fn from(p: Problem) -> Self {
        AppError::bad(match p { Problem::NoPermission | Problem::Expired => format!("Balasan tidak terkirim. {p}"), Problem::Other(t) => t })
    }
}
fn known(channel: &str) -> ApiResult<&'static str> {
    match channel { "shopee" => Ok("shopee"), "tiktok" => Ok("tiktok"), _ => Err(AppError::NotFound) }
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ChatTabs {
    pub whatsapp: i64,
    pub shopee: i64,
    pub tiktok: i64,
}
pub async fn waiting(db: &sqlx::PgPool) -> sqlx::Result<(i64, i64)> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("select count(*) filter (where c.channel = 'shopee'), count(*) filter (where c.channel = 'tiktok') from shop_chats c where {WAITING}"))).fetch_one(db).await
}
async fn tabs(_: User, State(st): State<AppState>) -> ApiResult<Json<ChatTabs>> {
    let (whatsapp, (shopee, tiktok)) = tokio::try_join!(chat::waiting(&st.db), waiting(&st.db))?;
    Ok(Json(ChatTabs { whatsapp, shopee, tiktok }))
}

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ShopChatRow {
    pub id: i64,
    pub name: String,
    pub snippet: String,
    /// "customer" | "ai" | "admin" | "system" (balasan otomatis bawaan aplikasinya)
    pub last_by: String,
    pub last_at: DateTime<Utc>,
    pub waiting: bool,
    /// Sebab AI mengopernya ke tim.
    pub handoff: Option<String>,
    /// AI diam sampai saat ini. null = tidak dijeda.
    pub paused_until: Option<DateTime<Utc>>,
}
fn columns() -> String {
    format!("c.id, coalesce(nullif(c.name, ''), 'Pembeli') as name, c.snippet, c.last_by, c.last_at, ({WAITING}) is true as waiting, c.handoff, case when c.paused_until > now() then c.paused_until end as paused_until")
}
#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub channel: String,
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub waiting: bool,
    #[serde(default)]
    pub limit: i64,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ShopChatPage {
    pub rows: Vec<ShopChatRow>,
    pub more: bool,
    pub waiting: i64,
    /// Tokonya tersambung dan kuncinya terpasang. null = belum sempat diperiksa.
    pub connected: Option<bool>,
    pub problem: Option<String>,
    /// "off" | "draft" | "auto"
    pub mode: String,
}
/// (tersambung, gangguan) dari putaran pekerja terakhir.
fn status(st: &AppState, channel: &str) -> (Option<bool>, Option<String>) {
    if st.cfg.market.is_none() || st.erp.is_none() {
        return (Some(false), None);
    }
    match &*st.market.lock().unwrap() {
        Some((list, problems)) => (Some(list.contains(&channel)), problems.get(channel).cloned()),
        None => (None, None),
    }
}
async fn list(_: User, State(st): State<AppState>, Query(q): Query<ListQuery>) -> ApiResult<Json<ShopChatPage>> {
    let channel = known(&q.channel)?;
    let limit = q.limit.clamp(30, 600);
    let mut b = QueryBuilder::<Postgres>::new(format!("select {} from shop_chats c where c.channel = ", columns()));
    b.push_bind(channel);
    if q.waiting {
        b.push(" and ").push(WAITING);
    }
    if !q.q.trim().is_empty() {
        b.push(" and c.name ilike ").push_bind(like(q.q.trim()));
    }
    b.push(" order by c.last_at desc, c.id desc limit ").push_bind(limit + 1);
    let (mut rows, count, mode): (Vec<ShopChatRow>, _, _) = tokio::try_join!(b.build_query_as().fetch_all(&st.db), waiting(&st.db), sync::mode(&st.db, channel))?;
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    let (connected, problem) = status(&st, channel);
    Ok(Json(ShopChatPage { rows, more, waiting: if channel == "shopee" { count.0 } else { count.1 }, connected, problem, mode }))
}

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ShopMessage {
    pub id: i64,
    pub by: String,
    pub text: String,
    pub at: DateTime<Utc>,
    /// Isi pesan khusus. Kosong untuk teks biasa, dan untuk kartu yang isinya tidak diberikan aplikasinya.
    #[sqlx(json(nullable))]
    pub card: Option<ShopCard>,
    /// Isi foto yang dibaca AI.
    pub seen: Option<String>,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ShopThread {
    pub chat: ShopChatRow,
    pub channel: String,
    pub customer: Option<ChatCustomer>,
    pub messages: Vec<ShopMessage>,
    pub more: bool,
    /// Usulan AI untuk pertanyaan yang belum dijawab.
    pub draft: Option<String>,
    pub mode: String,
}
#[derive(Debug, Deserialize)]
pub struct ThreadQuery {
    #[serde(default)]
    pub limit: i64,
}
/// Lengkapi kartu dengan data terkini: foto, harga, dan stok produk, serta keadaan pesanan.
async fn fill(db: &sqlx::PgPool, erp: Option<&sqlx::PgPool>, channel: &str, messages: &mut [ShopMessage]) -> sqlx::Result<()> {
    let cards = || messages.iter().filter_map(|m| m.card.as_ref());
    let items: Vec<String> = cards().flat_map(|c| c.products.iter().chain(c.talk.iter().filter_map(|l| l.product.as_ref()))).map(|p| p.id.clone()).collect();
    let numbers: Vec<String> = cards().filter(|c| c.kind == "order").map(|c| c.code.clone()).collect();
    type Row = (String, String, String, String, Option<i64>, i32);
    let products = async {
        if items.is_empty() { return Ok(vec![]) }
        sqlx::query_as::<_, Row>("select p.item_id, p.name, coalesce(nullif(nullif(p.image, ''), '-'), s.image, ''), p.url, case when p.channel = 'shopee' then p.price end, p.stock
            from shop_products p left join shop_products s on s.channel = 'shopee' and s.item_id = p.twin where p.channel = $1 and p.item_id = any($2)").bind(channel).bind(&items).fetch_all(db).await
    };
    let orders = async {
        if numbers.is_empty() { return Ok(vec![]) }
        if channel == "tiktok" { return Ok(card::tiktok_orders(erp, &numbers).await.into_iter().map(|(n, _, o)| (n, o.status, o.total, o.summary)).collect()) }
        sqlx::query_as::<_, (String, String, i64, String)>("select order_no, coalesce(status, ''), total, left(summary, 200) from orders where channel = $1 and order_no = any($2)").bind(channel).bind(&numbers).fetch_all(db).await
    };
    let (products, orders) = tokio::try_join!(products, orders)?;
    let products: HashMap<String, Row> = products.into_iter().map(|p| (p.0.clone(), p)).collect();
    let orders: HashMap<String, CardOrder> = orders.into_iter().map(|o| (o.0, CardOrder { status: o.1, total: o.2, summary: o.3 })).collect();
    for card in messages.iter_mut().filter_map(|m| m.card.as_mut()) {
        for p in card.products.iter_mut().chain(card.talk.iter_mut().filter_map(|l| l.product.as_mut())) {
            if let Some((_, name, image, url, price, stock)) = products.get(&p.id) {
                p.name.clone_from(name);
                p.image.clone_from(image);
                p.url.clone_from(url);
                p.price = p.price.or(*price);
                p.stock = p.stock.or(Some(*stock));
            }
        }
        card.order = orders.get(&card.code).filter(|_| card.kind == "order").cloned();
    }
    Ok(())
}
async fn show(_: User, State(st): State<AppState>, Path(id): Path<i64>, Query(q): Query<ThreadQuery>) -> ApiResult<Json<ShopThread>> {
    let limit = q.limit.clamp(50, 1000);
    let t = sync::target(&st.db, id).await?;
    let chat = sqlx::query_as::<_, ShopChatRow>(sqlx::AssertSqlSafe(format!("select {} from shop_chats c where c.id = $1", columns()))).bind(id).fetch_one(&st.db);
    let messages = sqlx::query_as::<_, ShopMessage>("select id, by, text, at, card - 'ids' as card, seen from shop_messages where chat_id = $1 order by at desc, id desc limit $2").bind(id).bind(limit + 1).fetch_all(&st.db);
    let customer = sqlx::query_as::<_, ChatCustomer>("select c.id, c.orders_count, c.total_spent, c.last_order_at, (select summary from orders o where o.customer_id = c.id and not o.cancelled order by o.ordered_at desc, o.id desc limit 1) as last_summary from customers c where case when $2 = 'shopee' then c.username = $1 else c.tiktok_id = (select h.user_id from shop_chats h where h.id = $3) end").bind(&t.name).bind(&t.channel).bind(id).fetch_optional(&st.db);
    let draft = sqlx::query_scalar::<_, String>("select r.text from ai_replies r join shop_chats c on c.id = r.chat_id where r.chat_id = $1 and r.action = 'draft' and c.last_by = 'customer' and r.question_id = (select max(m.id) from shop_messages m where m.chat_id = $1 and m.by = 'customer') order by r.id desc limit 1").bind(id).fetch_optional(&st.db);
    let (chat, mut messages, customer, draft, mode) = tokio::try_join!(chat, messages, customer, draft, sync::mode(&st.db, &t.channel))?;
    let more = messages.len() as i64 > limit;
    messages.truncate(limit as usize);
    messages.reverse();
    fill(&st.db, st.erp.as_ref(), &t.channel, &mut messages).await?;
    Ok(Json(ShopThread { chat, channel: t.channel, customer, messages, more, draft, mode }))
}
async fn reply(User(me): User, State(st): State<AppState>, Path(id): Path<i64>, Json(input): Json<ReplyInput>) -> ApiResult<StatusCode> {
    let text = input.text.trim();
    if !(1..=1000).contains(&text.chars().count()) {
        return Err(AppError::field("text", "Tulis balasan, paling panjang 1.000 huruf."));
    }
    let t: Target = sync::target(&st.db, id).await?;
    sync::reply(&st, &t, text).await?;
    tracing::info!("chat toko {id} dibalas oleh pengguna {}", me.id);
    Ok(StatusCode::NO_CONTENT)
}
/// Ambil alih menjeda AI 24 jam. Menyerahkan kembali juga menutup urusan yang dioper.
async fn switch(_: User, State(st): State<AppState>, Path(id): Path<i64>, Json(input): Json<ChatAiInput>) -> ApiResult<StatusCode> {
    let done = sqlx::query("update shop_chats set paused_until = case when $2 then null else now() + make_interval(hours => $3) end, handoff = case when $2 then null else handoff end where id = $1").bind(id).bind(input.on).bind(TAKE_OVER_HOURS).execute(&st.db).await?;
    if done.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    st.tell("chat");
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Pengetahuan AI

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct AiNote {
    pub id: i64,
    pub topic: String,
    pub body: String,
    /// "all" | "shop" (Shopee dan TikTok) | "wa"
    pub scope: String,
    pub updated_at: DateTime<Utc>,
}
#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct AiChannel {
    pub channel: String,
    /// "off" | "draft" | "auto"
    pub mode: String,
    pub products: i64,
    /// Produk tayang yang deskripsinya kosong: AI hanya tahu nama, harga, dan stoknya.
    pub no_description: i64,
    pub sold_out: i64,
    pub synced_at: Option<DateTime<Utc>>,
    /// Tujuh hari terakhir.
    pub sent: i64,
    pub drafts: i64,
    pub handoffs: i64,
    #[sqlx(skip)]
    pub connected: Option<bool>,
    #[sqlx(skip)]
    pub problem: Option<String>,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AiKnowledge {
    /// Kunci 9Router sudah dipasang di server.
    pub ready: bool,
    pub channels: Vec<AiChannel>,
    pub wa: AiWhatsapp,
    pub notes: Vec<AiNote>,
}
/// Pengetahuan yang disalurkan ke ChatGerCep.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AiWhatsapp {
    /// Kunci ChatGerCep sudah dipasang di server.
    pub connected: bool,
    pub on: bool,
    pub products: i64,
    pub notes: i64,
    /// Jawaban admin yang sudah dipelajari.
    pub learned: i64,
    pub synced_at: Option<DateTime<Utc>>,
    pub problem: Option<String>,
}
async fn knowledge(_: User, State(st): State<AppState>) -> ApiResult<Json<AiKnowledge>> {
    let channels = sqlx::query_as::<_, AiChannel>("select k.channel, coalesce((select value ->> k.channel from settings where key = 'shop_ai'), 'off') as mode, p.*, r.* from (values (1, 'shopee'), (2, 'tiktok')) k (n, channel)
        cross join lateral (select count(*) as products, count(*) filter (where description = '') as no_description, count(*) filter (where stock <= 0) as sold_out, max(synced_at) as synced_at from shop_products where channel = k.channel and active) p
        cross join lateral (select count(*) filter (where a.action = 'sent') as sent, count(*) filter (where a.action = 'draft') as drafts, count(*) filter (where a.action = 'handoff') as handoffs from ai_replies a join shop_chats c on c.id = a.chat_id where c.channel = k.channel and a.created_at > now() - interval '7 days') r
        order by k.n").fetch_all(&st.db);
    let notes = sqlx::query_as::<_, AiNote>("select id, topic, body, scope, updated_at from ai_notes order by scope = 'wa' desc, id").fetch_all(&st.db);
    let sent = sqlx::query_as::<_, (i64, i64)>("select count(*) filter (where key like 'produk:%'), count(*) filter (where key like 'aturan:%') from wa_knowledge").fetch_one(&st.db);
    let (mut channels, notes, sent, wa, on) = tokio::try_join!(channels, notes, sent, crate::knowledge::state(&st.db), crate::chat::bot_on(&st.db))?;
    let wa = AiWhatsapp { connected: st.cfg.chat.is_some(), on, products: sent.0, notes: sent.1, learned: wa.learned, synced_at: wa.at, problem: wa.error };
    for c in &mut channels {
        (c.connected, c.problem) = status(&st, &c.channel);
    }
    Ok(Json(AiKnowledge { ready: st.cfg.ai.is_some(), channels, wa, notes }))
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct AiModeInput {
    pub channel: String,
    pub mode: String,
}
async fn set_mode(Admin(me): Admin, State(st): State<AppState>, Json(input): Json<AiModeInput>) -> ApiResult<StatusCode> {
    let channel = known(&input.channel)?;
    if !["off", "draft", "auto"].contains(&input.mode.as_str()) {
        return Err(AppError::field("mode", "Pilihannya mati, siapkan draf, atau balas otomatis."));
    }
    if input.mode != "off" && st.cfg.ai.is_none() {
        return Err(AppError::conflict("Kunci 9Router belum dipasang di server, jadi AI belum bisa dinyalakan."));
    }
    // Hanya chat yang masuk mulai sekarang yang dijawab, bukan antrean lama.
    sqlx::query("insert into settings (key, value) values ('shop_ai', $1) on conflict (key) do update set value = settings.value || excluded.value").bind(Jsonb(serde_json::json!({channel: input.mode, format!("{channel}_since"): Utc::now()}))).execute(&st.db).await?;
    tracing::info!("AI {channel} diubah ke {} oleh pengguna {}", input.mode, me.id);
    st.tell("chat");
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct AiNoteInput {
    pub topic: String,
    pub body: String,
    pub scope: String,
}
impl AiNoteInput {
    fn clean(self) -> ApiResult<(String, String, String)> {
        let (topic, body) = (self.topic.trim().to_string(), self.body.trim().to_string());
        let mut f = Fields::default();
        f.check((2..=80).contains(&topic.chars().count()), "topic", "Isi judul, 2 sampai 80 huruf.");
        f.check((5..=3000).contains(&body.chars().count()), "body", "Isi catatan, 5 sampai 3.000 huruf.");
        f.check(["all", "shop", "wa"].contains(&self.scope.as_str()), "scope", "Pilih berlaku di mana.");
        f.done()?;
        Ok((topic, body, self.scope))
    }
}
fn taken(e: sqlx::Error) -> AppError {
    if e.as_database_error().is_some_and(|d| d.is_unique_violation()) { AppError::field("topic", "Judul ini sudah dipakai catatan lain.") } else { e.into() }
}
async fn add_note(_: Admin, State(st): State<AppState>, Json(input): Json<AiNoteInput>) -> ApiResult<StatusCode> {
    let (topic, body, scope) = input.clean()?;
    sqlx::query("insert into ai_notes (topic, body, scope) values ($1, $2, $3)").bind(topic).bind(body).bind(scope).execute(&st.db).await.map_err(taken)?;
    st.knowledge_wake.notify_one();
    Ok(StatusCode::CREATED)
}
async fn edit_note(_: Admin, State(st): State<AppState>, Path(id): Path<i64>, Json(input): Json<AiNoteInput>) -> ApiResult<StatusCode> {
    let (topic, body, scope) = input.clean()?;
    let done = sqlx::query("update ai_notes set topic = $2, body = $3, scope = $4, updated_at = now() where id = $1").bind(id).bind(topic).bind(body).bind(scope).execute(&st.db).await.map_err(taken)?;
    st.knowledge_wake.notify_one();
    if done.rows_affected() == 0 { Err(AppError::NotFound) } else { Ok(StatusCode::NO_CONTENT) }
}
async fn drop_note(_: Admin, State(st): State<AppState>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    sqlx::query("delete from ai_notes where id = $1").bind(id).execute(&st.db).await?;
    st.knowledge_wake.notify_one();
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct AiTestInput {
    pub channel: String,
    pub question: String,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AiTestResult {
    /// "reply" | "human" | "ignore"
    pub outcome: String,
    /// Balasannya, atau sebab dioper ke tim.
    pub text: String,
    pub products: Vec<String>,
    pub ms: i32,
}
/// Coba tanya: jalurnya sama dengan chat sungguhan, tetapi tidak ada yang dikirim atau dicatat.
async fn try_out(User(me): User, State(st): State<AppState>, Json(input): Json<AiTestInput>) -> ApiResult<Json<AiTestResult>> {
    let question = input.question.trim();
    if !(2..=1000).contains(&question.chars().count()) {
        return Err(AppError::field("question", "Tulis pertanyaannya, 2 sampai 1.000 huruf."));
    }
    if input.channel == "whatsapp" {
        let c = crate::chat::client(&st)?;
        // Sesi baru tiap pertanyaan: jawabannya tidak terpengaruh percobaan sebelumnya.
        let (text, ms) = crate::chatgercep::ask(&st.http, c, question, &format!("coba-{}-{}", me.id, Utc::now().timestamp_millis())).await?;
        return Ok(Json(AiTestResult { outcome: if text.is_empty() { "ignore" } else { "reply" }.into(), text, products: vec![], ms: ms as i32 }));
    }
    let channel = known(&input.channel)?;
    let ai = st.cfg.ai.as_ref().ok_or_else(|| AppError::conflict("Kunci 9Router belum dipasang di server."))?;
    let c = Context {
        question: question.into(), products: sync::catalog(&st.db, channel, None).await?, notes: sync::notes(&st.db).await?,
        app: if channel == "shopee" { "Shopee" } else { "TikTok Shop" }, ..Default::default()
    };
    let d = brain::decide(&st.http, ai, &c).await.map_err(|e| AppError::bad(format!("AI belum bisa menjawab. {e}")))?;
    let (outcome, text) = match d.outcome { Outcome::Reply(t) => ("reply", t), Outcome::Human(w) => ("human", w), Outcome::Ignore => ("ignore", String::new()) };
    let products = d.about.iter().filter_map(|id| c.products.iter().find(|p| &p.item_id == id)).map(|p| p.short()).collect();
    Ok(Json(AiTestResult { outcome: outcome.into(), text, products, ms: d.ms }))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/chat-tabs", get(tabs))
        .route("/shop-chats", get(list))
        .route("/shop-chats/{id}", get(show))
        .route("/shop-chats/{id}/reply", post(reply))
        .route("/shop-chats/{id}/ai", put(switch))
        .route("/ai", get(knowledge))
        .route("/ai/mode", put(set_mode))
        .route("/ai/test", post(try_out))
        .route("/ai/notes", post(add_note))
        .route("/ai/notes/{id}", put(edit_note).delete(drop_note))
}
