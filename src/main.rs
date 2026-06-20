use tokio::net::TcpListener;

use config::{HLS_HOST, HLS_PORT, PLUGOUT_ADDRESS, XOR_KEY};

mod config;
mod hls;
mod plugout;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let native = std::env::args().any(|arg| arg.starts_with("chrome-extension://"));

    init_logging();

    if native {
        run_native().await;
        return Ok(());
    }

    tracing::info!("plugout: {PLUGOUT_ADDRESS}");
    tracing::info!("hls: {HLS_HOST}:{HLS_PORT}");

    let plugout_listener = TcpListener::bind(PLUGOUT_ADDRESS).await?;
    let hls_listener = TcpListener::bind(format!("{HLS_HOST}:{HLS_PORT}")).await?;

    tokio::try_join!(
        axum::serve(plugout_listener, plugout::create_router(XOR_KEY)),
        axum::serve(hls_listener, hls::create_router()),
    )?;

    Ok(())
}

fn init_logging() {
    let builder = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                let directives = if cfg!(debug_assertions) {
                    concat!("info,", env!("CARGO_CRATE_NAME"), "=debug")
                } else {
                    "info"
                };
                tracing_subscriber::EnvFilter::new(directives)
            }),
        )
        .with_timer(tracing_subscriber::fmt::time::ChronoLocal::new(
            "%Y-%m-%d %H:%M:%S".to_owned(),
        ));

    let file = log_path().and_then(|path| {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()
    });

    match file {
        Some(file) => builder.with_writer(std::sync::Arc::new(file)).init(),
        None => builder.with_writer(std::io::stderr).init(),
    }
}

fn log_path() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let stem = exe.file_stem()?.to_string_lossy().into_owned();
    exe.parent().map(|dir| dir.join(format!("{stem}.log")))
}

async fn run_native() {
    match TcpListener::bind(format!("{HLS_HOST}:{HLS_PORT}")).await {
        Ok(listener) => {
            tracing::info!("hls: {HLS_HOST}:{HLS_PORT}");
            tokio::spawn(async move {
                let _ = axum::serve(listener, hls::create_router()).await;
            });
        }
        Err(_) => tracing::debug!("hls port busy — reuse existing instance"),
    }

    plugout::run_native().await;
}
