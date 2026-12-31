use crm::{MIGRATOR, app, auth, chat, config, erp, knowledge, market, state::AppState, wa};
use std::net::SocketAddr;

fn main() -> anyhow::Result<()> {
    config::load_dotenv();
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into())).init();
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?.block_on(run())
}

async fn run() -> anyhow::Result<()> {
    let st = AppState::connect(config::Config::from_env()?).await?;
    MIGRATOR.run(&st.db).await?;

    // crm buat-admin <email> <nama>: akun pertama. Kata sandi dari KATA_SANDI, atau dibuat acak dan ditampilkan sekali.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("buat-admin") {
        let (Some(email), Some(name)) = (args.get(2), args.get(3)) else { anyhow::bail!("Pakai: crm buat-admin <email> <nama>") };
        let given = std::env::var("KATA_SANDI").ok().filter(|v| !v.is_empty());
        let password = given.clone().unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string()[..16].to_string());
        auth::insert_user(&st.db, auth::UserInput { name: name.clone(), email: email.clone(), role: "admin".into(), active: true, password: password.clone() }).await?;
        println!("Admin {email} dibuat.{}", if given.is_none() { format!(" Kata sandi: {password}") } else { String::new() });
        return Ok(());
    }

    tokio::spawn(wa::worker(st.clone()));
    tokio::spawn(chat::worker(st.clone()));
    tokio::spawn(knowledge::worker(st.clone()));
    tokio::spawn(erp::worker(st.clone()));
    tokio::spawn(market::sync::worker(st.clone()));
    tokio::spawn(market::buyers::worker(st.clone()));
    let bind = st.cfg.bind.clone();
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    tracing::info!("CRM Seruni siap di {}", st.cfg.public_url);
    let closing = st.closing.clone();
    let stop = async move {
        shutdown().await;
        closing.send_replace(true);
    };
    axum::serve(listener, app(st).into_make_service_with_connect_info::<SocketAddr>()).with_graceful_shutdown(stop).await?;
    Ok(())
}

async fn shutdown() {
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("sinyal");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}
