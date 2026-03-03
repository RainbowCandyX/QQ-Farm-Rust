use crate::api::server::AppState;
use crate::services::analytics;

use axum::extract::State;
use axum::response::Json;
use std::sync::Arc;

pub async fn ping() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "ok": true }))
}

pub async fn get_analytics(
    State(state): State<Arc<AppState>>,
    axum::extract::Query(params): axum::extract::Query<AnalyticsQuery>,
) -> Json<serde_json::Value> {
    let sort = params.sort.unwrap_or_else(|| "exp".to_string());
    let results = analytics::analyze_plants(&state.game_config, &sort);
    Json(serde_json::to_value(results).unwrap())
}

#[derive(serde::Deserialize)]
pub struct AnalyticsQuery {
    pub sort: Option<String>,
}
