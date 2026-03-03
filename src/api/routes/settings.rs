use crate::api::server::AppState;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Json;
use serde::Deserialize;
use std::sync::Arc;

fn get_account_id(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-account-id")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

pub async fn get_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let account_id = get_account_id(&headers).ok_or(StatusCode::BAD_REQUEST)?;
    let store = state.store.read().await;
    let config = store.get_account_config(&account_id);
    let ui = &store.store.ui;
    let offline = &store.store.offline_reminder;

    Ok(Json(serde_json::json!({
        "automation": config.automation,
        "plantingStrategy": config.planting_strategy,
        "preferredSeedId": config.preferred_seed_id,
        "intervals": config.intervals,
        "friendQuietHours": config.friend_quiet_hours,
        "friendBlacklist": config.friend_blacklist,
        "ui": ui,
        "offlineReminder": offline,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSettingsRequest {
    pub planting_strategy: Option<String>,
    pub preferred_seed_id: Option<i64>,
    pub intervals: Option<serde_json::Value>,
    pub friend_quiet_hours: Option<serde_json::Value>,
}

pub async fn save_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<SaveSettingsRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let account_id = get_account_id(&headers).ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.store.write().await;
    let mut config = store.get_account_config(&account_id);

    if let Some(strategy) = req.planting_strategy {
        config.planting_strategy = strategy;
    }
    if let Some(seed_id) = req.preferred_seed_id {
        config.preferred_seed_id = seed_id;
    }
    if let Some(intervals) = req.intervals {
        if let Ok(i) = serde_json::from_value(intervals) {
            config.intervals = i;
        }
    }
    if let Some(quiet) = req.friend_quiet_hours {
        if let Ok(q) = serde_json::from_value(quiet) {
            config.friend_quiet_hours = q;
        }
    }

    store
        .set_account_config(&account_id, config)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    drop(store);

    // Sync to running bot
    let _ = state.engine.sync_config(&account_id).await;

    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct AutomationRequest {
    pub automation: serde_json::Value,
}

pub async fn save_automation(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<AutomationRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let account_id = get_account_id(&headers).ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.store.write().await;
    let mut config = store.get_account_config(&account_id);

    if let Ok(automation) = serde_json::from_value(req.automation) {
        config.automation = automation;
    }

    store
        .set_account_config(&account_id, config)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    drop(store);

    let _ = state.engine.sync_config(&account_id).await;

    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct ThemeRequest {
    pub theme: String,
}

pub async fn save_theme(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ThemeRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let mut store = state.store.write().await;
    store.store.ui.theme = req.theme;
    store.save().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineReminderRequest {
    pub channel: Option<String>,
    pub endpoint: Option<String>,
    pub token: Option<String>,
    pub title: Option<String>,
    pub msg: Option<String>,
    pub offline_delete_sec: Option<u64>,
}

pub async fn save_offline_reminder(
    State(state): State<Arc<AppState>>,
    Json(req): Json<OfflineReminderRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let mut store = state.store.write().await;
    let reminder = &mut store.store.offline_reminder;

    if let Some(channel) = req.channel {
        reminder.channel = channel;
    }
    if let Some(endpoint) = req.endpoint {
        reminder.endpoint = endpoint;
    }
    if let Some(token) = req.token {
        reminder.token = token;
    }
    if let Some(title) = req.title {
        reminder.title = title;
    }
    if let Some(msg) = req.msg {
        reminder.msg = msg;
    }
    if let Some(sec) = req.offline_delete_sec {
        reminder.offline_delete_sec = sec;
    }

    store.save().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
