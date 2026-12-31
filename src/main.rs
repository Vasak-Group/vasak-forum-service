#![allow(dead_code)]
#![allow(clippy::too_many_arguments)]

use std::sync::Arc;
use tokio::signal;
use tracing::info;

mod application;
mod config;
mod domain;
mod infrastructure;
mod presentation;

use application::services::{
    CategoryService, ForumService, PostService, ReportService, ResourceService, ThreadService, UserService,
};
use config::AppConfig;
use infrastructure::auth::AuthService;
use infrastructure::cache::create_cache;
use infrastructure::database::create_pool;
use presentation::middleware::apply_layers;
use presentation::routes::create_router;

use vasak_gamification::{
    engine::GamificationEngineImpl,
    events::NoopEventPublisher,
    repository::sqlx_store::SqlxGamificationStore,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing. Si RUST_LOG no esta seteado, por defecto en "info"
    // (sin esto el filtro cae en solo-ERROR y la app casi no loguea nada).
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .json()
        .init();

    // Load configuration
    let config = Arc::new(AppConfig::load()?);
    info!("Configuration loaded");

    // Create database pool
    let pool = create_pool(&config.database).await?;
    info!("Database pool created and migrations run");

    // Initialize cache (Redis if configured, otherwise in-memory)
    let cache = create_cache(config.redis.url.clone()).await?;
    info!("Cache initialized");

    // Create gamification engine
    let gamification_store = Arc::new(SqlxGamificationStore::new(pool.clone()));
    let event_publisher = Arc::new(NoopEventPublisher);
    let gamification_engine = Arc::new(GamificationEngineImpl::new(
        gamification_store,
        event_publisher,
    ));
    info!("Gamification engine initialized");

    // Create services
    let auth_service = Arc::new(AuthService::new(config.jwt.clone()));
    let user_service = Arc::new(UserService::new(
        pool.clone(),
        auth_service.clone(),
        cache.clone(),
        Some(gamification_engine.clone()),
    ));
    let category_service = Arc::new(CategoryService::new(pool.clone(), cache.clone()));
    let forum_service = Arc::new(ForumService::new(pool.clone()));
    let resource_service = Arc::new(ResourceService::new(pool.clone()));
    let thread_service = Arc::new(ThreadService::new(pool.clone(), cache.clone()));
    let post_service = Arc::new(PostService::new(pool.clone(), cache.clone()));
    let report_service = Arc::new(ReportService::new(pool.clone()));

    // Create router
    let app = create_router(
        user_service,
        auth_service.clone(),
        category_service,
        forum_service,
        resource_service,
        thread_service,
        post_service,
        report_service,
        gamification_engine,
        pool.clone(),
    );
    let app = apply_layers(app, &config);

    // Start server
    let addr = config.server.address();
    info!("Starting server on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    info!("Server stopped gracefully");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            info!("Received Ctrl+C, shutting down...");
        },
        _ = terminate => {
            info!("Received SIGTERM, shutting down...");
        },
    }
}
