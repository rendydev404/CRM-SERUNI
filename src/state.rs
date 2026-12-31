use crate::config::Config;
use sqlx::{PgPool, postgres::{PgConnectOptions, PgPoolOptions}};
use std::{collections::HashMap, str::FromStr, sync::{Arc, Mutex}, time::{Duration, Instant}};
use tokio::sync::{Notify, Semaphore, broadcast, watch};

/// Toko yang tersambung, dan gangguan per kanal.
type MarketStatus = (Vec<&'static str>, HashMap<&'static str, String>);
type LastSync = (Instant, Result<(), crate::chatgercep::Rejected>);

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cfg: Arc<Config>,
    /// Database ERP, dibaca saja.
    pub erp: Option<PgPool>,
    pub http: reqwest::Client,
    pub login_tries: Arc<Mutex<HashMap<String, (u32, Instant)>>>,
    /// Hitungan kata sandi (19 MB per hitungan) dan pembacaan berkas dibatasi jumlahnya sekaligus.
    pub hashing: Arc<Semaphore>,
    pub heavy: Arc<Semaphore>,
    /// Kapan chat terakhir disamakan dengan ChatGerCep, dan hasilnya.
    pub chat_sync: Arc<tokio::sync::Mutex<Option<LastSync>>>,
    /// Hitungan berat yang dipakai ulang selama datanya belum berubah.
    pub cache: Arc<crate::cache::Cache>,
    /// Hasil putaran terakhir penyalin chat toko. None = belum pernah berhasil.
    pub market: Arc<Mutex<Option<MarketStatus>>>,
    pub outbox_sync: Arc<tokio::sync::Mutex<()>>,
    /// Webhook: ada pesan baru, chat perlu disamakan sekarang.
    pub chat_wake: Arc<Notify>,
    /// Aturan toko diubah: pengetahuan AI WhatsApp perlu disamakan sekarang.
    pub knowledge_wake: Arc<Notify>,
    /// Topik yang berubah, diteruskan ke browser yang terbuka (live.rs).
    pub news: broadcast::Sender<&'static str>,
    /// true = server sedang dimatikan. Sambungan ke browser ditutup supaya tidak menahannya.
    pub closing: Arc<watch::Sender<bool>>,
}

impl AppState {
    pub async fn connect(cfg: Config) -> anyhow::Result<Self> {
        let opts = PgConnectOptions::from_str(&cfg.database_url)?.options([("statement_timeout", "20000")]);
        let db = pool(10).min_connections(1).connect_with(opts).await?;
        let erp = match &cfg.erp_url { Some(u) => Some(crate::erp::connect(u)?), None => None };
        Ok(Self { erp, ..Self::new(cfg, db)? })
    }

    pub fn new(cfg: Config, db: PgPool) -> anyhow::Result<Self> {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder().timeout(Duration::from_secs(15)).redirect(reqwest::redirect::Policy::none()).build()?;
        Ok(Self { db, erp: None, cfg: Arc::new(cfg), http, login_tries: Arc::default(), hashing: Arc::new(Semaphore::new(4)), heavy: Arc::new(Semaphore::new(2)), chat_sync: Arc::default(), cache: Arc::default(), market: Arc::default(), outbox_sync: Arc::default(), chat_wake: Arc::default(), knowledge_wake: Arc::default(), news: broadcast::channel(16).0, closing: Arc::new(watch::channel(false).0) })
    }

    pub async fn for_test(p: PgPool, cfg: Config) -> Self {
        let db = pool(4).connect_with(p.connect_options().as_ref().clone()).await.unwrap();
        Self::new(cfg, db).unwrap()
    }
}

/// Zona sesi WIB: `kolom::date` dan pembanding tanggal di SQL selalu tanggal Indonesia. Harus lewat `set` setelah tersambung,
/// karena sqlx selalu meminta UTC saat membuka koneksi dan itu mengalahkan opsi koneksi maupun setelan database.
fn pool(max: u32) -> PgPoolOptions {
    PgPoolOptions::new().max_connections(max).acquire_timeout(Duration::from_secs(5))
        .after_connect(|c, _| Box::pin(async move { sqlx::query("set time zone 'Asia/Jakarta'").execute(c).await.map(|_| ()) }))
}
