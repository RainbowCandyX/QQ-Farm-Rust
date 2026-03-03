use crate::api::server::AppState;
use crate::services::{farm, shop, task, warehouse};
use crate::util::time;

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

pub async fn get_lands(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let account_id = get_account_id(&headers).ok_or(StatusCode::BAD_REQUEST)?;

    let conn = state
        .engine
        .get_connection(&account_id)
        .await
        .ok_or(StatusCode::NOT_FOUND)?;

    match farm::get_all_lands(&conn).await {
        Ok(reply) => Ok(Json(serde_json::json!({
            "lands": serde_json::to_value(&reply.lands).unwrap_or_default(),
            "server_time": time::server_time_sec(),
        }))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[derive(Deserialize)]
pub struct FarmOperateRequest {
    #[serde(rename = "opType")]
    pub op_type: String,
}

pub async fn farm_operate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<FarmOperateRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let account_id = get_account_id(&headers).ok_or(StatusCode::BAD_REQUEST)?;

    let conn = state
        .engine
        .get_connection(&account_id)
        .await
        .ok_or(StatusCode::NOT_FOUND)?;

    let game_config = &state.game_config;
    let store = state.store.read().await;
    let config = store.get_account_config(&account_id);
    drop(store);

    let result = match req.op_type.as_str() {
        "harvest" | "all" => {
            match farm::get_all_lands(&conn).await {
                Ok(reply) => {
                    let analysis = farm::analyze_lands(&reply.lands);

                    // Water / Weed / Insecticide
                    if !analysis.need_water.is_empty() {
                        let ids: Vec<i64> = analysis.need_water.iter().map(|l| l.id).collect();
                        let _ = farm::water_land(&conn, ids).await;
                    }
                    if !analysis.need_weed.is_empty() {
                        let ids: Vec<i64> = analysis.need_weed.iter().map(|l| l.id).collect();
                        let _ = farm::weed_out(&conn, ids).await;
                    }
                    if !analysis.need_bug.is_empty() {
                        let ids: Vec<i64> = analysis.need_bug.iter().map(|l| l.id).collect();
                        let _ = farm::insecticide(&conn, ids).await;
                    }

                    // Harvest
                    if !analysis.harvestable.is_empty() {
                        let ids: Vec<i64> = analysis.harvestable.iter().map(|l| l.id).collect();
                        let _ = farm::harvest(&conn, ids).await;
                    }

                    // Remove dead plants
                    if !analysis.dead.is_empty() {
                        let ids: Vec<i64> = analysis.dead.iter().map(|l| l.id).collect();
                        let _ = farm::remove_plant(&conn, ids).await;
                    }

                    // Collect all plantable land IDs (empty + harvested + cleared dead)
                    let mut plant_ids: Vec<i64> = analysis.empty.iter().map(|l| l.id).collect();
                    plant_ids.extend(analysis.harvestable.iter().map(|l| l.id));
                    plant_ids.extend(analysis.dead.iter().map(|l| l.id));

                    // Plant seeds on all available land
                    if !plant_ids.is_empty() {
                        let user_state = conn.user_state.read().await;
                        let user_level = user_state.level;
                        drop(user_state);

                        if let Ok(Some((seed_id, _seed_price))) =
                            farm::find_best_seed(&conn, game_config, &config, user_level).await
                        {
                            // Buy seeds
                            let _ = shop::buy_goods(&conn, seed_id, plant_ids.len() as i64).await;
                            // Plant in chunks of 5
                            for chunk in plant_ids.chunks(5) {
                                let _ = farm::plant_seeds(&conn, seed_id, chunk.to_vec()).await;
                            }
                        }
                    }

                    Ok(())
                }
                Err(e) => Err(e),
            }
        }
        _ => Ok(()),
    };

    match result {
        Ok(()) => Ok(Json(serde_json::json!({ "ok": true }))),
        Err(e) => Ok(Json(serde_json::json!({ "ok": false, "error": e.to_string() }))),
    }
}

pub async fn get_seeds(
    State(state): State<Arc<AppState>>,
) -> Json<serde_json::Value> {
    // Return seed info from game config
    let plants: Vec<serde_json::Value> = state
        .game_config
        .seed_to_plant
        .values()
        .map(|p| {
            serde_json::json!({
                "seedId": p.seed_id,
                "name": p.name,
                "levelNeed": p.land_level_need,
                "exp": p.exp,
                "growPhases": p.grow_phases,
            })
        })
        .collect();

    Json(serde_json::json!(plants))
}

pub async fn get_bag(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let account_id = get_account_id(&headers).ok_or(StatusCode::BAD_REQUEST)?;

    let conn = state
        .engine
        .get_connection(&account_id)
        .await
        .ok_or(StatusCode::NOT_FOUND)?;

    match warehouse::get_bag(&conn).await {
        Ok(items) => {
            let enriched: Vec<serde_json::Value> = items
                .iter()
                .map(|item| {
                    let name = state.game_config.item_name(item.id);
                    serde_json::json!({
                        "id": item.id,
                        "count": item.count,
                        "uid": item.uid,
                        "name": name,
                    })
                })
                .collect();
            Ok(Json(serde_json::Value::Array(enriched)))
        }
        Err(_) => Ok(Json(serde_json::json!([]))),
    }
}

pub async fn get_tasks(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let account_id = get_account_id(&headers).ok_or(StatusCode::BAD_REQUEST)?;

    let conn = state
        .engine
        .get_connection(&account_id)
        .await
        .ok_or(StatusCode::NOT_FOUND)?;

    match task::get_task_info(&conn).await {
        Ok(info) => Ok(Json(serde_json::to_value(&info).unwrap_or_default())),
        Err(_) => Ok(Json(serde_json::json!({}))),
    }
}
