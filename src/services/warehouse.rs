use crate::config::constants::*;
use crate::config::game_config::GameConfig;
use crate::net::connection::GameConnection;
use crate::proto::{corepb, itempb};
use crate::worker::logger::BotLogger;

use anyhow::Result;
use std::sync::Arc;

/// Get inventory bag
pub async fn get_bag(conn: &GameConnection) -> Result<Vec<corepb::Item>> {
    let req = itempb::BagRequest {};
    let reply: itempb::BagReply = conn.rpc(ITEM_SERVICE, "Bag", &req).await?;
    Ok(reply.item_bag.map(|b| b.items).unwrap_or_default())
}

/// Sell items
pub async fn sell_items(
    conn: &GameConnection,
    items: Vec<corepb::Item>,
) -> Result<itempb::SellReply> {
    let req = itempb::SellRequest { items };
    conn.rpc(ITEM_SERVICE, "Sell", &req).await
}

/// Use an item on lands
pub async fn use_item(
    conn: &GameConnection,
    item_id: i64,
    count: i64,
    land_ids: Vec<i64>,
) -> Result<itempb::UseReply> {
    let req = itempb::UseRequest {
        item_id,
        count,
        land_ids,
    };
    conn.rpc(ITEM_SERVICE, "Use", &req).await
}

/// Sell all harvestable fruits in the inventory
pub async fn sell_all_fruits(
    conn: &GameConnection,
    game_config: &Arc<GameConfig>,
    logger: &BotLogger,
) -> Result<i64> {
    let bag = get_bag(conn).await?;

    // Find fruit items (items whose ID maps to a known fruit)
    let fruits: Vec<&corepb::Item> = bag
        .iter()
        .filter(|item| {
            item.count > 0 && game_config.fruit_to_plant.contains_key(&item.id)
        })
        .collect();

    if fruits.is_empty() {
        return Ok(0);
    }

    // Build per-item info for logging
    let fruit_infos: Vec<(String, i64, i64)> = fruits
        .iter()
        .map(|item| {
            let name = game_config
                .plant_by_fruit(item.id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| game_config.item_name(item.id).to_string());
            let unit_price = game_config.item_price(item.id);
            (name, item.count, unit_price)
        })
        .collect();

    let mut total_gold_gained: i64 = 0;

    // Sell in batches of 15
    for chunk in fruits.chunks(15) {
        let sell_items: Vec<corepb::Item> = chunk
            .iter()
            .map(|item| {
                let mut si = corepb::Item {
                    id: item.id,
                    count: item.count,
                    ..Default::default()
                };
                if item.uid > 0 {
                    si.uid = item.uid;
                }
                si
            })
            .collect();

        match sell_items_batch(conn, sell_items).await {
            Ok(gold) => {
                total_gold_gained += gold;
            }
            Err(e) => {
                logger.warn("仓库", "出售", &format!("批量出售失败, 尝试逐个出售: {}", e)).await;
                // Fallback to selling one by one
                for item in chunk.iter() {
                    let mut si = corepb::Item {
                        id: item.id,
                        count: item.count,
                        ..Default::default()
                    };
                    if item.uid > 0 {
                        si.uid = item.uid;
                    }
                    let single = vec![si];
                    match sell_items_batch(conn, single).await {
                        Ok(gold) => {
                            total_gold_gained += gold;
                        }
                        Err(e) => {
                            let name = game_config
                                .plant_by_fruit(item.id)
                                .map(|p| p.name.clone())
                                .unwrap_or_else(|| format!("ID={}", item.id));
                            logger.warn("仓库", "出售", &format!(
                                "跳过不可售物品: {} x{} ({})", name, item.count, e
                            )).await;
                        }
                    }
                }
            }
        }
    }

    if total_gold_gained > 0 {
        // Log per-item details
        let names: Vec<String> = fruit_infos
            .iter()
            .map(|(name, count, _)| format!("{}x{}", name, count))
            .collect();
        logger.info("仓库", "出售", &format!(
            "成功出售 {}，获得 {} 金币",
            names.join(", "),
            total_gold_gained,
        )).await;
    }

    Ok(total_gold_gained)
}

async fn sell_items_batch(conn: &GameConnection, items: Vec<corepb::Item>) -> Result<i64> {
    let reply = sell_items(conn, items).await?;
    let gold_gained: i64 = reply
        .get_items
        .iter()
        .filter(|i| i.id == ITEM_GOLD || i.id == ITEM_GOLD_ALT)
        .map(|i| i.count)
        .sum();
    Ok(gold_gained)
}

// Container IDs (their count is in seconds, not quantity - must not be "used")
const NORMAL_CONTAINER_ID: i64 = 1011;
const ORGANIC_CONTAINER_ID: i64 = 1012;
const CONTAINER_LIMIT_HOURS: f64 = 990.0;

// Fertilizer item IDs and their per-item hours
const FERTILIZER_RELATED_IDS: &[i64] = &[
    100003, 100004, // gift packs
    80001, 80002, 80003, 80004, // normal fertilizer
    80011, 80012, 80013, 80014, // organic fertilizer
];

fn fertilizer_hours(id: i64) -> (f64, bool) {
    // Returns (hours_per_item, is_organic)
    match id {
        80001 => (1.0, false),
        80002 => (4.0, false),
        80003 => (8.0, false),
        80004 => (12.0, false),
        80011 => (1.0, true),
        80012 => (4.0, true),
        80013 => (8.0, true),
        80014 => (12.0, true),
        _ => (1.0, false), // default for gift packs etc.
    }
}

fn is_fertilizer_item(id: i64, game_config: &GameConfig) -> bool {
    // Exclude containers
    if id == NORMAL_CONTAINER_ID || id == ORGANIC_CONTAINER_ID {
        return false;
    }
    if FERTILIZER_RELATED_IDS.contains(&id) {
        return true;
    }
    if let Some(info) = game_config.items.get(&id) {
        let t = info.interaction_type.to_lowercase();
        // Match "fertilizer" and "fertilizerpro" but NOT "fertilizerbucket"
        return t == "fertilizer" || t == "fertilizerpro";
    }
    false
}

/// Auto-open fertilizer gift packs
pub async fn auto_open_fertilizer_gift_packs(
    conn: &GameConnection,
    game_config: &Arc<GameConfig>,
    logger: &BotLogger,
) -> Result<()> {
    let bag = get_bag(conn).await?;

    // Read current container hours from bag
    let mut normal_hours: f64 = 0.0;
    let mut organic_hours: f64 = 0.0;
    for item in &bag {
        if item.id == NORMAL_CONTAINER_ID {
            normal_hours = item.count as f64 / 3600.0;
        } else if item.id == ORGANIC_CONTAINER_ID {
            organic_hours = item.count as f64 / 3600.0;
        }
    }

    // Merge same-id items and use
    let mut merged: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    for item in &bag {
        if item.count > 0 && is_fertilizer_item(item.id, game_config) {
            *merged.entry(item.id).or_insert(0) += item.count;
        }
    }

    for (id, raw_count) in &merged {
        let (per_hours, is_organic) = fertilizer_hours(*id);
        let current_hours = if is_organic { organic_hours } else { normal_hours };
        if current_hours >= CONTAINER_LIMIT_HOURS {
            continue;
        }
        let remain = CONTAINER_LIMIT_HOURS - current_hours;
        let max_by_hours = (remain / per_hours).floor() as i64;
        let use_count = (*raw_count).min(max_by_hours);
        if use_count <= 0 {
            continue;
        }

        let name = game_config
            .items
            .get(id)
            .map(|i| i.name.as_str())
            .unwrap_or("未知");
        logger.info("仓库", "使用化肥", &format!("使用化肥道具: {} x{}", name, use_count)).await;
        let _ = use_item(conn, *id, use_count, vec![]).await;

        if is_organic {
            organic_hours += use_count as f64 * per_hours;
        } else {
            normal_hours += use_count as f64 * per_hours;
        }
    }

    Ok(())
}
