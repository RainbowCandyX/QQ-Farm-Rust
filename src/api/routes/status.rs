use crate::api::server::AppState;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Json;
use std::sync::Arc;

fn get_account_id(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-account-id")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

pub async fn get_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let account_id = get_account_id(&headers).ok_or(StatusCode::BAD_REQUEST)?;
    let statuses = state.engine.statuses.read().await;

    match statuses.get(&account_id) {
        Some(status) => Ok(Json(serde_json::to_value(status).unwrap())),
        None => Ok(Json(serde_json::json!({
            "accountId": account_id,
            "connected": false,
        }))),
    }
}

pub async fn get_logs(
    State(state): State<Arc<AppState>>,
    axum::extract::Query(params): axum::extract::Query<LogsQuery>,
) -> Json<serde_json::Value> {
    let logs = state.engine.logs.read().await;
    let limit = params.limit.unwrap_or(100).min(1000);

    let filtered: Vec<_> = logs
        .iter()
        .filter(|log| {
            if let Some(ref account_id) = params.account_id {
                if &log.account_id != account_id {
                    return false;
                }
            }
            if let Some(ref module) = params.module {
                if &log.module != module {
                    return false;
                }
            }
            if let Some(ref keyword) = params.keyword {
                if !log.msg.contains(keyword) {
                    return false;
                }
            }
            true
        })
        .rev()
        .take(limit)
        .cloned()
        .collect();

    Json(serde_json::to_value(filtered).unwrap())
}

#[derive(serde::Deserialize)]
pub struct LogsQuery {
    pub limit: Option<usize>,
    #[serde(rename = "accountId")]
    pub account_id: Option<String>,
    pub module: Option<String>,
    pub keyword: Option<String>,
}

pub async fn get_daily_gifts(
    State(_state): State<Arc<AppState>>,
    _headers: HeaderMap,
) -> Json<serde_json::Value> {
    // TODO: implement daily gifts overview
    Json(serde_json::json!({
        "email": { "claimed": false },
        "vip": { "claimed": false },
        "monthCard": { "claimed": false },
        "share": { "claimed": false },
        "openServer": { "claimed": false },
        "freeGifts": { "claimed": false },
    }))
}
