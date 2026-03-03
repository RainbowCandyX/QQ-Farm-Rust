use crate::config::constants::*;
use crate::config::game_config::GameConfig;
use crate::net::connection::GameConnection;
use crate::proto::plantpb;
use crate::services::shop;
use crate::store::config::AccountConfig;
use crate::util::time;
use crate::worker::logger::BotLogger;

use anyhow::Result;
use std::sync::Arc;

/// Analysis of all lands by status
#[derive(Debug, Default)]
pub struct LandAnalysis {
    pub harvestable: Vec<plantpb::LandInfo>,
    pub growing: Vec<plantpb::LandInfo>,
    pub empty: Vec<plantpb::LandInfo>,
    pub dead: Vec<plantpb::LandInfo>,
    pub need_water: Vec<plantpb::LandInfo>,
    pub need_weed: Vec<plantpb::LandInfo>,
    pub need_bug: Vec<plantpb::LandInfo>,
    pub unlockable: Vec<plantpb::LandInfo>,
    pub upgradable: Vec<plantpb::LandInfo>,
}

/// Get current growth phase for a plant
pub fn get_current_phase(plant: &plantpb::PlantInfo) -> (i32, Option<&plantpb::PlantPhaseInfo>) {
    let now = time::server_time_sec();

    // Find latest phase whose begin_time has passed
    for phase_info in plant.phases.iter().rev() {
        if phase_info.begin_time > 0 && phase_info.begin_time <= now {
            return (phase_info.phase, Some(phase_info));
        }
    }

    // Fallback: only when ALL begin_times are 0 (server indicates current state, e.g. dead/mature)
    let all_zero = plant.phases.iter().all(|p| p.begin_time == 0);
    if all_zero {
        if let Some(last) = plant.phases.last() {
            if last.phase != PHASE_UNKNOWN {
                return (last.phase, Some(last));
            }
        }
    }

    // Growing plant with all phases in the future — use first phase
    if let Some(first) = plant.phases.first() {
        if first.phase != PHASE_UNKNOWN {
            return (first.phase, Some(first));
        }
    }

    (PHASE_UNKNOWN, None)
}

/// Analyze all lands into categories
pub fn analyze_lands(lands: &[plantpb::LandInfo]) -> LandAnalysis {
    let mut analysis = LandAnalysis::default();
    let _now = time::server_time_sec();

    for land in lands {
        if !land.unlocked {
            if land.could_unlock {
                analysis.unlockable.push(land.clone());
            }
            continue;
        }

        if land.could_upgrade {
            analysis.upgradable.push(land.clone());
        }

        match &land.plant {
            None => {
                analysis.empty.push(land.clone());
            }
            Some(plant) => {
                let (phase, _phase_info) = get_current_phase(plant);

                // Check needs
                if plant.dry_num > 0 {
                    analysis.need_water.push(land.clone());
                }
                if !plant.weed_owners.is_empty() {
                    analysis.need_weed.push(land.clone());
                }
                if !plant.insect_owners.is_empty() {
                    analysis.need_bug.push(land.clone());
                }

                match phase {
                    PHASE_MATURE => {
                        analysis.harvestable.push(land.clone());
                    }
                    PHASE_DEAD => {
                        analysis.dead.push(land.clone());
                    }
                    _ => {
                        if phase == PHASE_UNKNOWN && plant.phases.is_empty() {
                            analysis.empty.push(land.clone());
                        } else {
                            analysis.growing.push(land.clone());
                        }
                    }
                }
            }
        }
    }

    analysis
}

/// Get all lands from server
pub async fn get_all_lands(conn: &GameConnection) -> Result<plantpb::AllLandsReply> {
    let req = plantpb::AllLandsRequest { host_gid: 0 };
    conn.rpc(PLANT_SERVICE, "AllLands", &req).await
}

/// Harvest crops from specified lands
pub async fn harvest(conn: &GameConnection, land_ids: Vec<i64>) -> Result<plantpb::HarvestReply> {
    if land_ids.is_empty() {
        return Ok(plantpb::HarvestReply::default());
    }
    let req = plantpb::HarvestRequest {
        land_ids,
        host_gid: 0,
        is_all: false,
    };
    conn.rpc(PLANT_SERVICE, "Harvest", &req).await
}

/// Water lands
pub async fn water_land(
    conn: &GameConnection,
    land_ids: Vec<i64>,
) -> Result<plantpb::WaterLandReply> {
    if land_ids.is_empty() {
        return Ok(plantpb::WaterLandReply::default());
    }
    let req = plantpb::WaterLandRequest {
        land_ids,
        host_gid: 0,
    };
    conn.rpc(PLANT_SERVICE, "WaterLand", &req).await
}

/// Remove weeds
pub async fn weed_out(
    conn: &GameConnection,
    land_ids: Vec<i64>,
) -> Result<plantpb::WeedOutReply> {
    if land_ids.is_empty() {
        return Ok(plantpb::WeedOutReply::default());
    }
    let req = plantpb::WeedOutRequest {
        land_ids,
        host_gid: 0,
    };
    conn.rpc(PLANT_SERVICE, "WeedOut", &req).await
}

/// Kill insects
pub async fn insecticide(
    conn: &GameConnection,
    land_ids: Vec<i64>,
) -> Result<plantpb::InsecticideReply> {
    if land_ids.is_empty() {
        return Ok(plantpb::InsecticideReply::default());
    }
    let req = plantpb::InsecticideRequest {
        land_ids,
        host_gid: 0,
    };
    conn.rpc(PLANT_SERVICE, "Insecticide", &req).await
}

/// Remove (dead) plants
pub async fn remove_plant(
    conn: &GameConnection,
    land_ids: Vec<i64>,
) -> Result<plantpb::RemovePlantReply> {
    if land_ids.is_empty() {
        return Ok(plantpb::RemovePlantReply::default());
    }
    let req = plantpb::RemovePlantRequest { land_ids };
    conn.rpc(PLANT_SERVICE, "RemovePlant", &req).await
}

/// Plant seeds on specified lands
pub async fn plant_seeds(
    conn: &GameConnection,
    seed_id: i64,
    land_ids: Vec<i64>,
) -> Result<plantpb::PlantReply> {
    if land_ids.is_empty() {
        return Ok(plantpb::PlantReply::default());
    }
    let req = plantpb::PlantRequest {
        land_and_seed: Default::default(),
        items: vec![plantpb::PlantItem {
            seed_id,
            land_ids,
            auto_slave: false,
        }],
    };
    conn.rpc(PLANT_SERVICE, "Plant", &req).await
}

/// Apply fertilizer to lands
pub async fn fertilize(
    conn: &GameConnection,
    land_ids: Vec<i64>,
    fertilizer_id: i64,
) -> Result<plantpb::FertilizeReply> {
    if land_ids.is_empty() {
        return Ok(plantpb::FertilizeReply::default());
    }
    let req = plantpb::FertilizeRequest {
        land_ids,
        fertilizer_id,
    };
    conn.rpc(PLANT_SERVICE, "Fertilize", &req).await
}

/// Unlock a land
pub async fn unlock_land(
    conn: &GameConnection,
    land_id: i64,
) -> Result<plantpb::UnlockLandReply> {
    let req = plantpb::UnlockLandRequest {
        land_id,
        do_shared: false,
    };
    conn.rpc(PLANT_SERVICE, "UnlockLand", &req).await
}

/// Upgrade a land
pub async fn upgrade_land(
    conn: &GameConnection,
    land_id: i64,
) -> Result<plantpb::UpgradeLandReply> {
    let req = plantpb::UpgradeLandRequest { land_id };
    conn.rpc(PLANT_SERVICE, "UpgradeLand", &req).await
}

/// Find the best seed based on planting strategy
/// Returns (seed_id, price) if found
pub async fn find_best_seed(
    conn: &GameConnection,
    game_config: &GameConfig,
    config: &AccountConfig,
    user_level: i64,
) -> Result<Option<(i64, i64)>> {
    // Get available seeds from shop
    let goods = shop::get_seed_shop(conn).await?;

    // Filter to seeds we can buy (unlocked, level met)
    let available: Vec<_> = goods
        .iter()
        .filter(|g| {
            g.unlocked && {
                // Check level requirement from conditions
                let level_ok = g.conds.iter().all(|c| {
                    if c.r#type == 1 {
                        // MIN_LEVEL
                        user_level >= c.param
                    } else {
                        true
                    }
                });
                level_ok
            }
        })
        .collect();

    if available.is_empty() {
        return Ok(None);
    }

    let strategy = &config.planting_strategy;

    match strategy.as_str() {
        "preferred" => {
            if config.preferred_seed_id > 0 {
                // Check if preferred seed is available
                if let Some(g) = available.iter().find(|g| g.item_id == config.preferred_seed_id) {
                    return Ok(Some((config.preferred_seed_id, g.price)));
                }
            }
            // Fallback to highest level
            find_by_strategy(&available, game_config, "level")
        }
        "level" => find_by_strategy(&available, game_config, "level"),
        "max_exp" => find_by_strategy(&available, game_config, "max_exp"),
        "max_fert_exp" => find_by_strategy(&available, game_config, "max_fert_exp"),
        "max_profit" => find_by_strategy(&available, game_config, "max_profit"),
        "max_fert_profit" => find_by_strategy(&available, game_config, "max_fert_profit"),
        _ => find_by_strategy(&available, game_config, "level"),
    }
}

fn find_by_strategy(
    available: &[&crate::proto::shoppb::GoodsInfo],
    game_config: &GameConfig,
    strategy: &str,
) -> Result<Option<(i64, i64)>> {
    let mut best_seed: Option<(i64, i64)> = None;
    let mut best_score: f64 = f64::NEG_INFINITY;

    for goods in available {
        let seed_id = goods.item_id;
        let price = goods.price;

        if let Some(plant) = game_config.plant_by_seed(seed_id) {
            let total_secs = GameConfig::total_grow_secs(&plant.grow_phases);
            if total_secs <= 0 {
                continue;
            }

            let exp = plant.exp as f64;
            let fruit_count = plant.fruit.as_ref().map(|f| f.count).unwrap_or(0) as f64;
            let fruit_id = plant.fruit.as_ref().map(|f| f.id).unwrap_or(0);
            let fruit_price = game_config.item_price(fruit_id) as f64;
            let sell_value = fruit_count * fruit_price;
            let secs = total_secs as f64;

            let score = match strategy {
                "level" => plant.land_level_need as f64,
                "max_exp" => exp / secs * 3600.0,
                "max_fert_exp" => {
                    // Fertilizer halves grow time
                    exp / (secs / 2.0) * 3600.0
                }
                "max_profit" => (sell_value - price as f64) / secs * 3600.0,
                "max_fert_profit" => {
                    // Assume fertilizer cost ~100 per use
                    (sell_value - price as f64 - 100.0) / (secs / 2.0) * 3600.0
                }
                _ => plant.land_level_need as f64,
            };

            if score > best_score {
                best_score = score;
                best_seed = Some((seed_id, price));
            }
        }
    }

    Ok(best_seed)
}

/// Format grow time in human-readable form
fn format_grow_time(secs: i64) -> String {
    if secs >= 3600 {
        let hours = secs / 3600;
        let mins = (secs % 3600) / 60;
        if mins > 0 {
            format!("{}小时{}分钟", hours, mins)
        } else {
            format!("{}小时", hours)
        }
    } else {
        format!("{}分钟", secs / 60)
    }
}

/// Run full farm check cycle
pub async fn check_farm(
    conn: &GameConnection,
    game_config: &Arc<GameConfig>,
    config: &AccountConfig,
    logger: &BotLogger,
) -> Result<()> {
    let reply = get_all_lands(conn).await?;
    let analysis = analyze_lands(&reply.lands);

    let mut harvest_count = 0;
    let mut plant_count = 0;

    // Water / Weed / Insecticide
    if !analysis.need_water.is_empty() {
        let ids: Vec<i64> = analysis.need_water.iter().map(|l| l.id).collect();
        logger.info("农场", "浇水", &format!("浇水 {} 块地", ids.len())).await;
        let _ = water_land(conn, ids).await;
    }
    if !analysis.need_weed.is_empty() {
        let ids: Vec<i64> = analysis.need_weed.iter().map(|l| l.id).collect();
        logger.info("农场", "除草", &format!("除草 {} 块地", ids.len())).await;
        let _ = weed_out(conn, ids).await;
    }
    if !analysis.need_bug.is_empty() {
        let ids: Vec<i64> = analysis.need_bug.iter().map(|l| l.id).collect();
        logger.info("农场", "除虫", &format!("除虫 {} 块地", ids.len())).await;
        let _ = insecticide(conn, ids).await;
    }

    // Harvest mature crops
    if !analysis.harvestable.is_empty() {
        let ids: Vec<i64> = analysis.harvestable.iter().map(|l| l.id).collect();
        harvest_count = ids.len();
        logger.info("农场", "收获作物", &format!("收获完成 {} 块土地", ids.len())).await;
        let _ = harvest(conn, ids).await;
    }

    // Handle empty/dead lands - plant new seeds
    let empty_ids: Vec<i64> = analysis.empty.iter().map(|l| l.id).collect();
    let dead_ids: Vec<i64> = analysis.dead.iter().map(|l| l.id).collect();

    if !dead_ids.is_empty() {
        let ids_str = dead_ids.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(",");
        logger.info("农场", "清理枯株", &format!("已铲除 {} 块 ({})", dead_ids.len(), ids_str)).await;
        let _ = remove_plant(conn, dead_ids.clone()).await;
    }

    let mut all_plant_ids = empty_ids;
    all_plant_ids.extend(dead_ids);

    if !all_plant_ids.is_empty() {
        let user_state = conn.user_state.read().await;
        let user_level = user_state.level;
        drop(user_state);

        if let Ok(Some((seed_id, seed_price))) = find_best_seed(conn, game_config, config, user_level).await {
            let seed_name = game_config
                .plant_by_seed(seed_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| format!("ID={}", seed_id));
            let grow_secs = game_config
                .plant_by_seed(seed_id)
                .map(|p| GameConfig::total_grow_secs(&p.grow_phases))
                .unwrap_or(0);
            let grow_time = format_grow_time(grow_secs);

            logger.info("仓库", "选择种子", &format!(
                "最佳种子: {} ({}) 价格={}金币 生长{}",
                seed_name, seed_id, seed_price, grow_time
            )).await;

            // Buy seeds
            let total_cost = seed_price * all_plant_ids.len() as i64;
            let _ = shop::buy_goods(conn, seed_id, all_plant_ids.len() as i64).await;
            logger.info("仓库", "购买种子", &format!(
                "已购买 {}种子 x{}, 花费 {} 金币",
                seed_name, all_plant_ids.len(), total_cost
            )).await;

            // Plant
            let ids_str = all_plant_ids.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(",");
            for chunk in all_plant_ids.chunks(5) {
                let _ = plant_seeds(conn, seed_id, chunk.to_vec()).await;
                tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
            }
            plant_count = all_plant_ids.len();
            logger.info("农场", "种植种子", &format!(
                "已在 {} 块地种植 ({})", plant_count, ids_str
            )).await;
        }
    }

    // Fertilize if configured
    if config.automation.fertilizer != "none" {
        let reply = get_all_lands(conn).await?;
        let growing: Vec<i64> = reply
            .lands
            .iter()
            .filter(|l| {
                l.unlocked
                    && l.plant.as_ref().map_or(false, |p| {
                        let (phase, _) = get_current_phase(p);
                        phase != PHASE_MATURE && phase != PHASE_DEAD && phase != PHASE_UNKNOWN
                    })
            })
            .map(|l| l.id)
            .collect();

        if !growing.is_empty() {
            match config.automation.fertilizer.as_str() {
                "normal" | "both" => {
                    logger.info("农场", "施肥", &format!("施普通肥 {} 块地", growing.len())).await;
                    let _ = fertilize(conn, growing.clone(), ITEM_NORMAL_FERT).await;
                }
                _ => {}
            }
            match config.automation.fertilizer.as_str() {
                "organic" | "both" => {
                    logger.info("农场", "施肥", &format!("施有机肥 {} 块地", growing.len())).await;
                    let _ = fertilize(conn, growing, ITEM_ORGANIC_FERT).await;
                }
                _ => {}
            }
        }
    }

    // Upgrade lands if configured
    if config.automation.land_upgrade {
        for land in &analysis.upgradable {
            logger.info("农场", "升级", &format!("升级土地 {}", land.id)).await;
            let _ = upgrade_land(conn, land.id).await;
        }
    }

    // Unlock lands
    for land in &analysis.unlockable {
        logger.info("农场", "解锁", &format!("解锁土地 {}", land.id)).await;
        let _ = unlock_land(conn, land.id).await;
    }

    // Summary log
    if harvest_count > 0 || plant_count > 0 {
        logger.info("农场", "农场巡查", &format!(
            "[收:{} 长:{}] → 收获{}/种植{}",
            analysis.harvestable.len(),
            analysis.growing.len(),
            harvest_count,
            plant_count,
        )).await;
    }

    Ok(())
}
