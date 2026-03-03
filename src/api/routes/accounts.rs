use crate::api::server::AppState;
use crate::store::accounts::Account;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Json;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Serialize)]
pub struct AccountResponse {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub enabled: bool,
    pub running: bool,
    pub remarks: String,
}

pub async fn list_accounts(State(state): State<Arc<AppState>>) -> Json<Vec<AccountResponse>> {
    let accounts = state.accounts.read().await;
    let engine = &state.engine;

    let mut result = Vec::new();
    for account in &accounts.data.accounts {
        let running = engine.is_running(&account.id).await;
        result.push(AccountResponse {
            id: account.id.clone(),
            name: account.name.clone(),
            platform: account.platform.clone(),
            enabled: account.enabled,
            running,
            remarks: account.remarks.clone(),
        });
    }

    Json(result)
}

#[derive(Deserialize)]
pub struct CreateAccountRequest {
    pub id: Option<String>,
    pub name: Option<String>,
    pub code: String,
    pub platform: Option<String>,
    pub enabled: Option<bool>,
    pub remarks: Option<String>,
}

pub async fn create_account(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateAccountRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let id = req.id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

    let account = Account {
        id: id.clone(),
        name: req.name.unwrap_or_default(),
        code: req.code,
        platform: req.platform.unwrap_or_else(|| "qq".to_string()),
        gid: 0,
        enabled: req.enabled.unwrap_or(true),
        created_at: chrono::Utc::now().to_rfc3339(),
        remarks: req.remarks.unwrap_or_default(),
    };

    let mut accounts = state.accounts.write().await;
    accounts
        .add_or_update(account)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Auto-start if enabled
    if req.enabled.unwrap_or(true) {
        let _ = state.engine.start_bot(&id).await;
    }

    Ok(Json(serde_json::json!({ "ok": true, "id": id })))
}

pub async fn delete_account(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    // Stop if running
    let _ = state.engine.stop_bot(&id).await;

    let mut accounts = state.accounts.write().await;
    accounts
        .delete(&id)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn start_account(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    state
        .engine
        .start_bot(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn stop_account(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    state
        .engine
        .stop_bot(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct ReloginRequest {
    pub code: String,
}

pub async fn relogin_account(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Json(req): Json<ReloginRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    // Stop if running
    let _ = state.engine.stop_bot(&id).await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // Update the account code
    let mut accounts = state.accounts.write().await;
    let account = accounts
        .data
        .accounts
        .iter_mut()
        .find(|a| a.id == id)
        .ok_or(StatusCode::NOT_FOUND)?;
    account.code = req.code;
    accounts.save().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    drop(accounts);

    // Restart bot
    let _ = state.engine.start_bot(&id).await;

    Ok(Json(serde_json::json!({ "ok": true })))
}
