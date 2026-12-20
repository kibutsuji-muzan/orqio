use orqio_api::{build_router, state::AppState};
use orqio_core::AppConfig;
use orqio_db::{create_pool, run_migrations};
use std::{net::SocketAddr, sync::Arc};
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,orqio_api=debug,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Arc::new(AppConfig::from_env()?);
    let pool = create_pool(&config.database_url).await?;
    run_migrations(&pool).await?;

    let state = AppState {
        pool,
        config: config.clone(),
        started_at: chrono::Utc::now(),
    };

    let app = build_router(state);
    let addr: SocketAddr = format!("{}:{}", config.api_host, config.api_port).parse()?;
    info!(%addr, simulation_mode = config.simulation_mode, "Starting Orqio API server");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            info!("Shutting down Orqio API server");
        })
        .await?;

    Ok(())
}
