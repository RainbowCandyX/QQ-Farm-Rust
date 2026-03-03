use crate::api::server::AppState;
use crate::services::friend;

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

pub async fn get_friends(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let account_id = get_account_id(&headers).ok_or(StatusCode::BAD_REQUEST)?;

    // Return cached data if available
    {
        let cache = state.engine.friends_cache.read().await;
        if let Some(cached) = cache.get(&account_id) {
            return Ok(Json(cached.clone()));
        }
    }

    // No cache - fetch directly via connection
    let conn = state
        .engine
        .get_connection(&account_id)
        .await
        .ok_or(StatusCode::NOT_FOUND)?;

    match friend::get_all_friends(&conn).await {
        Ok(friends) => {
            let data = serde_json::to_value(&friends).unwrap_or_default();
            // Update cache
            state.engine.friends_cache.write().await.insert(account_id, data.clone());
            Ok(Json(data))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn get_friend_blacklist(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<i64>>, StatusCode> {
    let account_id = get_account_id(&headers).ok_or(StatusCode::BAD_REQUEST)?;
    let store = state.store.read().await;
    let config = store.get_account_config(&account_id);
    Ok(Json(config.friend_blacklist))
}

#[derive(Deserialize)]
pub struct ToggleBlacklistRequest {
    pub gid: i64,
}

pub async fn toggle_friend_blacklist(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ToggleBlacklistRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let account_id = get_account_id(&headers).ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.store.write().await;
    let mut config = store.get_account_config(&account_id);

    if let Some(pos) = config.friend_blacklist.iter().position(|&g| g == req.gid) {
        config.friend_blacklist.remove(pos);
    } else {
        config.friend_blacklist.push(req.gid);
    }

    store
        .set_account_config(&account_id, config)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Sync config to running bot
    let _ = state.engine.sync_config(&account_id).await;

    Ok(Json(serde_json::json!({ "ok": true })))
}
