//! Pesan otomatis: sistem memilih jenis pesan dari keadaan pesanan. Satu orang paling banyak satu pesan per hari,
//! dan satu jenis pesan hanya sekali untuk pesanan yang sama (dijaga kunci unik di database).
use crate::{auth::{Admin, User}, error::{ApiResult, AppError}, state::AppState, templates::{self, WaTemplate}};
use axum::{Json, Router, extract::{Path, State}, http::StatusCode, routing::put};
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use std::collections::HashSet;
use ts_rs::TS;

struct Rule {
    kind: &'static str,
    /// Syarat pesanan `o` milik pelanggan `c`. Angka harinya juga disebut di layar (web/src/lib/rules.ts).
    when: &'static str,
    /// Jarak minimal sejak pesan otomatis terakhir ke orang yang sama.
    gap: &'static str,
    /// Bagian nama template yang cocok, untuk pilihan awal.
    hint: &'static str,
    /// Bagian nama template sejenis, untuk mengenali pesan yang sudah dikirim ERP.
    same: &'static str,
}
/// Urutan = yang didahulukan bila satu orang memenuhi beberapa syarat.
const RULES: [Rule; 4] = [
    Rule {
        kind: "unpaid", gap: "1 day", hint: "belum_selesai", same: "belum_selesai",
        when: "o.status = 'unpaid' and o.ordered_at between now() - interval '3 days' and now() - interval '2 hours'
            and not exists (select 1 from orders n where n.customer_id = c.id and not n.cancelled and n.ordered_at >= o.ordered_at)",
    },
    Rule {
        kind: "shipped", gap: "1 day", hint: "resi_pesanan", same: "resi_pesanan",
        when: "not o.cancelled and o.tracking <> '' and o.status in ('packed', 'shipped') and o.ordered_at > now() - interval '30 days' and coalesce(o.shipped_at, o.ordered_at) > now() - interval '5 days'",
    },
    Rule {
        kind: "thanks", gap: "1 day", hint: "terima_kasih_pembeli", same: "terima_kasih",
        // Tidak menyusul kabar resi, dan tidak berulang untuk orang yang belanja beberapa kali dalam seminggu.
        when: "not o.cancelled and o.status is distinct from 'refund' and o.ordered_at > now() - interval '7 days'
            and not exists (select 1 from wa_messages q where q.customer_id = c.id and q.kind in ('thanks', 'shipped') and q.sent_at > now() - interval '7 days')",
    },
    Rule {
        kind: "repeat", gap: "14 days", hint: "beli_lagi", same: "beli_lagi",
        when: "not o.cancelled and o.status is distinct from 'refund' and o.ordered_at = c.last_order_at and o.ordered_at between now() - interval '45 days' and now() - interval '30 days'
            and not exists (select 1 from chats h where h.phone_key = c.phone_key and h.last_at > now() - interval '3 days')",
    },
];

/// Pesanan `o` milik `c` masih pantas dikirimi jenis ini. Pesan sejenis yang sudah dikirim dari luar CRM (ERP) sejak pesanannya dibuat tidak diulang.
fn fits(r: &Rule) -> String {
    format!("(o.auto and not c.opted_out and c.phone_key ~ '^8[0-9]{{8,12}}$' and {}
        and not exists (select 1 from wa_outbox s join wa_templates t on t.sendwia_id = s.template_id where s.phone_key = c.phone_key and s.at >= o.ordered_at and s.status <> 'failed' and strpos(t.name, '{}') > 0
            and not exists (select 1 from wa_messages p where p.external_id = s.message_id)))", r.when, r.same)
}

#[derive(sqlx::FromRow)]
struct Saved {
    kind: String,
    enabled: bool,
    template_id: Option<i64>,
}
/// Jenis pesan yang menyala dan templatenya siap, urut yang didahulukan.
pub async fn ready(db: &PgPool) -> sqlx::Result<Vec<(&'static str, WaTemplate)>> {
    let saved: Vec<Saved> = sqlx::query_as("select kind, enabled, template_id from wa_rules").fetch_all(db).await?;
    let all = templates::all(db).await?;
    Ok(RULES.iter().filter_map(|r| {
        let s = saved.iter().find(|s| s.kind == r.kind && s.enabled)?;
        let t = all.iter().find(|t| Some(t.id) == s.template_id && t.problem().is_none())?;
        Some((r.kind, t.clone()))
    }).collect())
}

/// Buang antrean yang sudah tidak pantas (sudah dibayar, sudah beli lagi, aturannya dimatikan). Yang diminta orang lewat "Kirim lagi" dibiarkan.
pub async fn drop_stale(conn: &mut PgConnection, kinds: &[&str]) -> sqlx::Result<()> {
    let still = RULES.iter().filter(|r| kinds.contains(&r.kind)).map(|r| format!("(w.kind = '{}' and {})", r.kind, fits(r))).collect::<Vec<_>>();
    let still = if still.is_empty() { "false".to_string() } else { still.join(" or ") };
    let gone = format!("w.status = 'scheduled' and w.round = 0 and not exists (select 1 from orders o join customers c on c.id = o.customer_id where o.id = w.order_id and ({still}))");
    // Yang pernah dicoba dikirim tidak dihapus: mungkin saja sebenarnya terkirim.
    sqlx::query(AssertSqlSafe(format!("update wa_messages w set status = 'skipped', error = 'Keadaan pesanannya sudah berubah.' where {gone} and w.attempts > 0"))).execute(&mut *conn).await?;
    sqlx::query(AssertSqlSafe(format!("delete from wa_messages w where {gone}"))).execute(&mut *conn).await?;
    Ok(())
}

/// Pilih siapa dikirimi apa, lalu masukkan ke antrean. Hasilnya id pelanggan yang baru masuk antrean.
pub async fn plan(st: &AppState) -> anyhow::Result<HashSet<i64>> {
    let ready = ready(&st.db).await?;
    let kinds: Vec<&str> = ready.iter().map(|r| r.0).collect();
    let mut tx = st.db.begin().await?;
    // Satu perencana saja: dua yang bersamaan bisa memilih dua pesan berbeda untuk orang yang sama.
    sqlx::query("select pg_advisory_xact_lock(77011)").execute(&mut *tx).await?;
    drop_stale(&mut tx, &kinds).await?;
    let picks = RULES.iter().enumerate().filter(|(_, r)| kinds.contains(&r.kind)).map(|(i, r)| {
        format!("select o.id, o.customer_id, o.ordered_at, '{kind}' as kind, {i} as rank from orders o join customers c on c.id = o.customer_id where {fits}
            and not exists (select 1 from wa_messages p where p.customer_id = c.id and (p.status in ('scheduled', 'sending') or p.sent_at > now() - interval '{gap}'))
            and not exists (select 1 from wa_messages p where p.order_id = o.id and p.kind = '{kind}')", kind = r.kind, fits = fits(r), gap = r.gap)
    }).collect::<Vec<_>>();
    let added = if picks.is_empty() {
        vec![]
    } else {
        sqlx::query_scalar(AssertSqlSafe(format!("insert into wa_messages (customer_id, order_id, kind) select distinct on (customer_id) customer_id, id, kind from ({}) t order by customer_id, rank, ordered_at desc, id desc
            on conflict do nothing returning customer_id", picks.join(" union all ")))).fetch_all(&mut *tx).await?
    };
    tx.commit().await?;
    // Antrean yang mendadak besar: tanpa hitungan baru, PostgreSQL mengira tabelnya masih kosong dan putaran berikutnya sangat lambat.
    if added.len() > 500 {
        sqlx::query("analyze wa_messages").execute(&st.db).await?;
    }
    Ok(added.into_iter().collect())
}

/// Aturan yang belum punya template diberi yang namanya cocok dan sudah siap. Pilihan admin tidak disentuh.
pub async fn assign(db: &PgPool) -> sqlx::Result<()> {
    let empty: Vec<String> = sqlx::query_scalar("select kind from wa_rules where template_id is null").fetch_all(db).await?;
    if empty.is_empty() {
        return Ok(());
    }
    let all = templates::all(db).await?;
    for r in RULES.iter().filter(|r| empty.iter().any(|e| e == r.kind)) {
        // Yang memberi tahu cara berhenti didahulukan.
        let mut fit: Vec<&WaTemplate> = all.iter().filter(|t| t.name.contains(r.hint) && t.problem().is_none()).collect();
        fit.sort_by_key(|t| (t.footer.is_empty(), t.name.clone()));
        if let Some(t) = fit.first() {
            sqlx::query("update wa_rules set template_id = $2 where kind = $1 and template_id is null").bind(r.kind).bind(t.id).execute(db).await?;
        }
    }
    Ok(())
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct WaRule {
    /// "unpaid" | "shipped" | "thanks" | "repeat"
    pub kind: String,
    pub enabled: bool,
    pub template: Option<WaTemplate>,
    /// Sebab jenis ini belum bisa dikirim.
    pub problem: Option<String>,
    pub waiting: i64,
    pub sent: i64,
}
pub async fn list(db: &PgPool) -> sqlx::Result<Vec<WaRule>> {
    let saved = sqlx::query_as::<_, Saved>("select kind, enabled, template_id from wa_rules").fetch_all(db);
    let counts = sqlx::query_as::<_, (String, i64, i64)>("select kind, count(*) filter (where status in ('scheduled', 'sending')), count(*) filter (where status in ('sent', 'delivered', 'read')) from wa_messages group by kind").fetch_all(db);
    let (saved, counts, all) = tokio::try_join!(saved, counts, templates::all(db))?;
    Ok(RULES.iter().filter_map(|r| {
        let s = saved.iter().find(|s| s.kind == r.kind)?;
        let template = all.iter().find(|t| Some(t.id) == s.template_id).cloned();
        let problem = match &template {
            None => Some("Belum ada template yang dipilih.".to_string()),
            Some(t) => t.problem().map(String::from),
        };
        let n = counts.iter().find(|c| c.0 == r.kind);
        Some(WaRule { kind: r.kind.into(), enabled: s.enabled, template, problem, waiting: n.map_or(0, |n| n.1), sent: n.map_or(0, |n| n.2) })
    }).collect())
}
/// Template dari satu jenis pesan, untuk "Kirim tes".
pub async fn template(db: &PgPool, kind: &str) -> sqlx::Result<Option<WaTemplate>> {
    let id: Option<i64> = sqlx::query_scalar("select template_id from wa_rules where kind = $1").bind(kind).fetch_optional(db).await?.flatten();
    match id { Some(id) => templates::find(db, id).await, None => Ok(None) }
}
/// Jenis pesan yang memakai template ini.
pub async fn users(db: &PgPool, template: i64) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar("select kind from wa_rules where template_id = $1").bind(template).fetch_all(db).await
}

/// Hanya isian yang dikirim yang berubah.
#[derive(Debug, Deserialize, TS)]
#[ts(export, optional_fields)]
pub struct WaRuleInput {
    pub enabled: Option<bool>,
    pub template_id: Option<i64>,
}
async fn save(_: Admin, State(st): State<AppState>, Path(kind): Path<String>, Json(input): Json<WaRuleInput>) -> ApiResult<StatusCode> {
    if let Some(id) = input.template_id
        && let Some(p) = templates::find(&st.db, id).await?.ok_or(AppError::NotFound)?.problem()
    {
        return Err(AppError::bad(p));
    }
    let n = sqlx::query("update wa_rules set enabled = coalesce($2, enabled), template_id = coalesce($3, template_id) where kind = $1").bind(&kind).bind(input.enabled).bind(input.template_id).execute(&st.db).await?.rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    plan(&st).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Pilih ulang sekarang juga, tanpa menunggu putaran berikutnya.
async fn replan(_: User, State(st): State<AppState>) -> ApiResult<Json<usize>> {
    Ok(Json(plan(&st).await?.len()))
}

pub fn router() -> Router<AppState> {
    Router::new().route("/wa/rules/{kind}", put(save)).route("/wa/plan", axum::routing::post(replan))
}
