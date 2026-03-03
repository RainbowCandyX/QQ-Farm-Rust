mod api;
mod config;
mod net;
mod proto;
mod runtime;
mod services;
mod store;
mod util;
mod worker;

use crate::api::auth::{SharedTokenStore, TokenStore};
use crate::api::server::{create_router, AppState};
use crate::config::constants::DEFAULT_ADMIN_PORT;
use crate::config::game_config::GameConfig;
use crate::runtime::engine::RuntimeEngine;
use crate::store::accounts::AccountsManager;
use crate::store::config::StoreManager;

use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let port = std::env::var("ADMIN_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_ADMIN_PORT);

    // Determine data directory
    let data_dir = PathBuf::from("data");
    if !data_dir.exists() {
        std::fs::create_dir_all(&data_dir)?;
    }

    tracing::info!("Loading game config...");
    let game_config = Arc::new(GameConfig::load(&data_dir)?);
    tracing::info!(
        "Loaded {} plants, {} items, {} levels",
        game_config.plants.len(),
        game_config.items.len(),
        game_config.role_levels.len(),
    );

    tracing::info!("Loading store...");
    let store_manager = StoreManager::load(&data_dir)?;
    let store: Arc<RwLock<StoreManager>> = Arc::new(RwLock::new(store_manager));

    tracing::info!("Loading accounts...");
    let accounts_manager = AccountsManager::load(&data_dir)?;
    let num_accounts = accounts_manager.data.accounts.len();
    let accounts = Arc::new(RwLock::new(accounts_manager));

    let tokens: SharedTokenStore = Arc::new(RwLock::new(TokenStore::new()));

    let engine = Arc::new(RuntimeEngine::new(
        store.clone(),
        accounts.clone(),
        game_config.clone(),
    ));

    // Start event processing loop
    engine.clone().start_event_loop().await;

    let state = Arc::new(AppState {
        store,
        accounts,
        game_config,
        engine: engine.clone(),
        tokens,
    });

    let app = create_router(state);

    // Auto-start enabled accounts
    tracing::info!("Auto-starting {} accounts...", num_accounts);
    engine.auto_start().await;

    let addr = format!("0.0.0.0:{}", port);
    tracing::info!("Server starting on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
