use crate::api::auth::SharedTokenStore;
use crate::api::routes::{accounts, farm, friends, misc, qr, settings, status};
use crate::api::ws;
use crate::config::game_config::GameConfig;
use crate::runtime::engine::RuntimeEngine;
use crate::store::accounts::AccountsManager;
use crate::store::config::SharedStore;

use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{Html, IntoResponse, Json};
use axum::routing::{delete, get, post};
use axum::Router;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::{Any, CorsLayer};

pub struct AppState {
    pub store: SharedStore,
    pub accounts: Arc<RwLock<AccountsManager>>,
    pub game_config: Arc<GameConfig>,
    pub engine: Arc<RuntimeEngine>,
    pub tokens: SharedTokenStore,
}

pub fn create_router(state: Arc<AppState>) -> Router {
    let cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_origin(Any)
        .allow_headers(Any);

    let api_routes = Router::new()
        // Auth
        .route("/api/login", post(api_login))
        .route("/api/auth/validate", get(api_validate))
        .route("/api/logout", post(api_logout))
        .route("/api/admin/change-password", post(api_change_password))
        // Accounts
        .route("/api/accounts", get(accounts::list_accounts))
        .route("/api/accounts", post(accounts::create_account))
        .route("/api/accounts/{id}", delete(accounts::delete_account))
        .route("/api/accounts/{id}/start", post(accounts::start_account))
        .route("/api/accounts/{id}/stop", post(accounts::stop_account))
        .route("/api/accounts/{id}/relogin", post(accounts::relogin_account))
        // Farm / Personal
        .route("/api/lands", get(farm::get_lands))
        .route("/api/farm/operate", post(farm::farm_operate))
        .route("/api/seeds", get(farm::get_seeds))
        .route("/api/bag", get(farm::get_bag))
        .route("/api/tasks", get(farm::get_tasks))
        // Friends
        .route("/api/friends", get(friends::get_friends))
        .route("/api/friend-blacklist", get(friends::get_friend_blacklist))
        .route(
            "/api/friend-blacklist/toggle",
            post(friends::toggle_friend_blacklist),
        )
        // Settings
        .route("/api/settings", get(settings::get_settings))
        .route("/api/settings/save", post(settings::save_settings))
        .route("/api/automation", post(settings::save_automation))
        .route("/api/settings/theme", post(settings::save_theme))
        .route(
            "/api/settings/offline-reminder",
            post(settings::save_offline_reminder),
        )
        // Status & Logs
        .route("/api/status", get(status::get_status))
        .route("/api/logs", get(status::get_logs))
        .route("/api/daily-gifts", get(status::get_daily_gifts))
        // Misc
        .route("/api/ping", get(misc::ping))
        .route("/api/analytics", get(misc::get_analytics))
        // QR Login
        .route("/api/qr/create", post(qr::qr_create))
        .route("/api/qr/check", post(qr::qr_check))
        // WebSocket
        .route("/ws", get(ws_handler));

    let frontend_routes = Router::new()
        .route("/", get(index_page))
        .route("/login", get(login_page))
        .route("/accounts", get(index_page))
        .route("/friends", get(index_page))
        .route("/settings", get(index_page))
        .route("/analytics", get(index_page))
        .route("/personal", get(index_page));

    Router::new()
        .merge(api_routes)
        .merge(frontend_routes)
        .layer(cors)
        .with_state(state)
}

async fn ws_handler(
    State(state): State<Arc<AppState>>,
    ws: axum::extract::WebSocketUpgrade,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| ws::handle_ws(socket, state.engine.clone()))
}

// ============ Auth endpoints ============

#[derive(serde::Deserialize)]
struct LoginRequest {
    password: String,
}

async fn api_login(
    State(state): State<Arc<AppState>>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let store = state.store.read().await;
    let hash = &store.store.admin_password_hash;

    if crate::api::auth::verify_password(&req.password, hash) {
        let mut tokens = state.tokens.write().await;
        let token = tokens.generate_token();
        Ok(Json(serde_json::json!({ "ok": true, "token": token })))
    } else {
        Ok(Json(
            serde_json::json!({ "ok": false, "error": "密码错误" }),
        ))
    }
}

async fn api_validate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = headers
        .get("x-admin-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let tokens = state.tokens.read().await;
    if tokens.validate_token(token) {
        Ok(Json(serde_json::json!({ "ok": true })))
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

async fn api_logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Json<serde_json::Value> {
    if let Some(token) = headers.get("x-admin-token").and_then(|v| v.to_str().ok()) {
        let mut tokens = state.tokens.write().await;
        tokens.remove_token(token);
    }
    Json(serde_json::json!({ "ok": true }))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChangePasswordRequest {
    old_password: String,
    new_password: String,
}

async fn api_change_password(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ChangePasswordRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let mut store = state.store.write().await;
    let hash = &store.store.admin_password_hash;

    if !crate::api::auth::verify_password(&req.old_password, hash) {
        return Ok(Json(
            serde_json::json!({ "ok": false, "error": "旧密码错误" }),
        ));
    }

    store.store.admin_password_hash = crate::api::auth::hash_password(&req.new_password);
    store.save().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

// ============ Frontend pages (askama templates) ============

async fn index_page() -> Html<String> {
    Html(include_str!("../../templates/index.html").to_string())
}

async fn login_page() -> Html<String> {
    Html(include_str!("../../templates/login.html").to_string())
}
