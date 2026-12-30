//! Kabar langsung ke browser (SSE): browser tidak perlu bertanya terus, cukup memuat ulang saat ada yang berubah.
//! Isinya hanya topik ("chat", "wa"), tidak pernah data customer.
use crate::{auth::User, state::AppState};
use axum::{Router, extract::State, response::sse::{Event, KeepAlive, Sse}, routing::get};
use futures_util::{Stream, StreamExt, stream};
use std::{convert::Infallible, time::Duration};
use tokio::{sync::broadcast::error::RecvError, time::Instant};

/// Browser menyambung lagi sendiri setelah ini, dan sesinya diperiksa ulang.
const MAX_AGE: Duration = Duration::from_secs(3600);

impl AppState {
    /// Beri tahu semua browser yang terbuka. Tidak ada yang terbuka bukan masalah.
    pub fn tell(&self, topic: &'static str) {
        let _ = self.news.send(topic);
    }
    /// Kabar pesan masuk datang lewat webhook, jadi pertanyaan berkala cukup sesekali sebagai cadangan.
    pub fn realtime(&self) -> bool {
        self.cfg.wa_webhook_secret.is_some()
    }
}

async fn events(_: User, State(st): State<AppState>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let end = Instant::now() + MAX_AGE;
    let news = stream::unfold((st.news.subscribe(), st.closing.subscribe()), move |(mut news, mut closing)| async move {
        let topic = tokio::select! {
            t = news.recv() => match t {
                Ok(t) => t,
                // Tertinggal terlalu jauh: minta semuanya dimuat ulang.
                Err(RecvError::Lagged(_)) => "all",
                Err(RecvError::Closed) => return None,
            },
            () = async { let _ = closing.wait_for(|c| *c).await; } => return None,
            () = tokio::time::sleep_until(end) => return None,
        };
        Some((topic, (news, closing)))
    });
    let hello = st.realtime().then_some("live");
    Sse::new(stream::iter(hello).chain(news).map(|t| Ok(Event::default().data(t)))).keep_alive(KeepAlive::new().interval(Duration::from_secs(25)))
}

pub fn router() -> Router<AppState> {
    Router::new().route("/events", get(events))
}
