use crate::config::constants::*;
use crate::config::game_config::GameConfig;
use crate::net::connection::GameConnection;
use crate::proto::{friendpb, plantpb, visitpb};
use crate::services::{farm, warehouse};
use crate::store::config::AccountConfig;
use crate::util::time;
use crate::worker::logger::BotLogger;

use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;

/// Operation limits tracker
#[derive(Debug, Default)]
pub struct OperationLimits {
    pub limits: HashMap<i64, plantpb::OperationLimit>,
}

impl OperationLimits {
    pub fn update(&mut self, limits: &[plantpb::OperationLimit]) {
        for limit in limits {
            self.limits.insert(limit.id, limit.clone());
        }
    }

    pub fn can_operate(&self, op_id: i64) -> bool {
        match self.limits.get(&op_id) {
            Some(limit) => limit.day_times < limit.day_times_lt,
            None => true,
        }
    }

    pub fn can_get_exp(&self, op_id: i64) -> bool {
        match self.limits.get(&op_id) {
            Some(limit) => limit.day_exp_times < limit.day_ex_times_lt,
            None => true,
        }
    }
}

/// Get all friends
pub async fn get_all_friends(conn: &GameConnection) -> Result<Vec<friendpb::GameFriend>> {
    let req = friendpb::GetAllRequest {};
    let reply: friendpb::GetAllReply = conn.rpc(FRIEND_SERVICE, "GetAll", &req).await?;
    Ok(reply.game_friends)
}

/// Enter a friend's farm
pub async fn enter_friend_farm(
    conn: &GameConnection,
    host_gid: i64,
) -> Result<visitpb::EnterReply> {
    let req = visitpb::EnterRequest {
        host_gid,
        reason: 2, // FRIEND
    };
    conn.rpc(VISIT_SERVICE, "Enter", &req).await
}

/// Leave a friend's farm
pub async fn leave_friend_farm(conn: &GameConnection, host_gid: i64) -> Result<()> {
    let req = visitpb::LeaveRequest { host_gid };
    let _: visitpb::LeaveReply = conn.rpc(VISIT_SERVICE, "Leave", &req).await?;
    Ok(())
}

/// Help water a friend's crops
pub async fn help_water(
    conn: &GameConnection,
    host_gid: i64,
    land_ids: Vec<i64>,
) -> Result<plantpb::WaterLandReply> {
    let req = plantpb::WaterLandRequest {
        land_ids,
        host_gid,
    };
    conn.rpc(PLANT_SERVICE, "WaterLand", &req).await
}

/// Help remove weeds from a friend's farm
pub async fn help_weed(
    conn: &GameConnection,
    host_gid: i64,
    land_ids: Vec<i64>,
) -> Result<plantpb::WeedOutReply> {
    let req = plantpb::WeedOutRequest {
        land_ids,
        host_gid,
    };
    conn.rpc(PLANT_SERVICE, "WeedOut", &req).await
}

/// Help kill insects on a friend's farm
pub async fn help_insecticide(
    conn: &GameConnection,
    host_gid: i64,
    land_ids: Vec<i64>,
) -> Result<plantpb::InsecticideReply> {
    let req = plantpb::InsecticideRequest {
        land_ids,
        host_gid,
    };
    conn.rpc(PLANT_SERVICE, "Insecticide", &req).await
}

/// Steal (harvest) from a friend's farm
pub async fn steal_harvest(
    conn: &GameConnection,
    host_gid: i64,
    land_ids: Vec<i64>,
) -> Result<plantpb::HarvestReply> {
    let req = plantpb::HarvestRequest {
        land_ids,
        host_gid,
        is_all: false,
    };
    conn.rpc(PLANT_SERVICE, "Harvest", &req).await
}

/// Put insects on a friend's farm
pub async fn put_insects(
    conn: &GameConnection,
    host_gid: i64,
    land_ids: Vec<i64>,
) -> Result<plantpb::PutInsectsReply> {
    let req = plantpb::PutInsectsRequest {
        host_gid,
        land_ids,
    };
    conn.rpc(PLANT_SERVICE, "PutInsects", &req).await
}

/// Put weeds on a friend's farm
pub async fn put_weeds(
    conn: &GameConnection,
    host_gid: i64,
    land_ids: Vec<i64>,
) -> Result<plantpb::PutWeedsReply> {
    let req = plantpb::PutWeedsRequest {
        host_gid,
        land_ids,
    };
    conn.rpc(PLANT_SERVICE, "PutWeeds", &req).await
}

/// Analyze friend's lands
pub fn analyze_friend_lands(
    lands: &[plantpb::LandInfo],
    my_gid: i64,
) -> FriendLandAnalysis {
    let mut analysis = FriendLandAnalysis::default();

    for land in lands {
        if !land.unlocked {
            continue;
        }

        if let Some(plant) = &land.plant {
            let (phase, _) = farm::get_current_phase(plant);

            // Check if we can steal (mature, stealable, not yet stolen by us)
            if phase == PHASE_MATURE
                && plant.stealable
                && plant.left_fruit_num > 0
                && !plant.stealers.contains(&my_gid)
            {
                analysis.stealable.push(land.clone());
            }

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

            // Check if we can place weeds/insects (no existing and not mature/dead)
            if phase != PHASE_MATURE && phase != PHASE_DEAD && phase != PHASE_UNKNOWN {
                if plant.weed_owners.is_empty() {
                    analysis.can_put_weed.push(land.clone());
                }
                if plant.insect_owners.is_empty() {
                    analysis.can_put_insect.push(land.clone());
                }
            }
        }
    }

    analysis
}

#[derive(Debug, Default)]
pub struct FriendLandAnalysis {
    pub stealable: Vec<plantpb::LandInfo>,
    pub need_water: Vec<plantpb::LandInfo>,
    pub need_weed: Vec<plantpb::LandInfo>,
    pub need_bug: Vec<plantpb::LandInfo>,
    pub can_put_weed: Vec<plantpb::LandInfo>,
    pub can_put_insect: Vec<plantpb::LandInfo>,
}

/// Run the friend visit cycle
pub async fn check_friends(
    conn: &GameConnection,
    game_config: &Arc<GameConfig>,
    config: &AccountConfig,
    op_limits: &mut OperationLimits,
    logger: &BotLogger,
    prefetched_friends: Option<Vec<friendpb::GameFriend>>,
) -> Result<()> {
    // Check quiet hours
    if config.friend_quiet_hours.enabled
        && time::is_in_quiet_hours(
            &config.friend_quiet_hours.start,
            &config.friend_quiet_hours.end,
        )
    {
        tracing::debug!("好友访问静默时间, 跳过");
        return Ok(());
    }

    let friends = match prefetched_friends {
        Some(f) => f,
        None => get_all_friends(conn).await?,
    };
    if friends.is_empty() {
        return Ok(());
    }

    let my_gid = {
        let state = conn.user_state.read().await;
        state.gid
    };

    // Sort friends: prioritize those with stealable crops
    let mut sorted_friends = friends.clone();
    sorted_friends.sort_by(|a, b| {
        let a_steal = a.plant.as_ref().map(|p| p.steal_plant_num).unwrap_or(0);
        let b_steal = b.plant.as_ref().map(|p| p.steal_plant_num).unwrap_or(0);
        b_steal.cmp(&a_steal)
    });

    let total_friends = sorted_friends.len();
    let mut total_stolen = 0i64;
    let mut total_helped = 0i64;
    let mut summary_parts: Vec<String> = Vec::new();

    for friend in &sorted_friends {
        // Skip self
        if friend.gid == my_gid {
            continue;
        }
        // Skip blacklisted friends
        if config.friend_blacklist.contains(&friend.gid) {
            continue;
        }

        // Enter friend's farm
        let enter_reply = match enter_friend_farm(conn, friend.gid).await {
            Ok(reply) => reply,
            Err(e) => {
                logger.warn("好友", "进入农场", &format!("进入好友 {} 的农场失败: {}", friend.name, e)).await;
                continue;
            }
        };

        let analysis = analyze_friend_lands(&enter_reply.lands, my_gid);
        let mut friend_actions: Vec<String> = Vec::new();

        // Help operations
        if config.automation.friend_help {
            // Water
            if !analysis.need_water.is_empty() && op_limits.can_operate(OP_HELP_WATER) {
                let should_help = !config.automation.friend_help_exp_limit
                    || op_limits.can_get_exp(OP_HELP_WATER);
                if should_help {
                    let ids: Vec<i64> = analysis.need_water.iter().map(|l| l.id).collect();
                    if let Ok(reply) = help_water(conn, friend.gid, ids.clone()).await {
                        op_limits.update(&reply.operation_limits);
                        friend_actions.push(format!("浇水{}", ids.len()));
                        total_helped += ids.len() as i64;
                    }
                }
            }

            // Weed
            if !analysis.need_weed.is_empty() && op_limits.can_operate(OP_HELP_WEED) {
                let should_help = !config.automation.friend_help_exp_limit
                    || op_limits.can_get_exp(OP_HELP_WEED);
                if should_help {
                    let ids: Vec<i64> = analysis.need_weed.iter().map(|l| l.id).collect();
                    if let Ok(reply) = help_weed(conn, friend.gid, ids.clone()).await {
                        op_limits.update(&reply.operation_limits);
                        friend_actions.push(format!("除草{}", ids.len()));
                        total_helped += ids.len() as i64;
                    }
                }
            }

            // Insecticide
            if !analysis.need_bug.is_empty() && op_limits.can_operate(OP_HELP_INSECT) {
                let should_help = !config.automation.friend_help_exp_limit
                    || op_limits.can_get_exp(OP_HELP_INSECT);
                if should_help {
                    let ids: Vec<i64> = analysis.need_bug.iter().map(|l| l.id).collect();
                    if let Ok(reply) = help_insecticide(conn, friend.gid, ids.clone()).await {
                        op_limits.update(&reply.operation_limits);
                        friend_actions.push(format!("除虫{}", ids.len()));
                        total_helped += ids.len() as i64;
                    }
                }
            }
        }

        // Steal
        if config.automation.friend_steal
            && !analysis.stealable.is_empty()
            && op_limits.can_operate(OP_STEAL)
        {
            let ids: Vec<i64> = analysis.stealable.iter().map(|l| l.id).collect();
            let steal_count = ids.len() as i64;

            // Get plant names from the stealable lands
            let plant_names: Vec<String> = analysis
                .stealable
                .iter()
                .filter_map(|l| l.plant.as_ref().map(|p| p.name.clone()))
                .collect::<std::collections::HashSet<_>>()
                .into_iter()
                .collect();
            let plant_names_str = if plant_names.is_empty() {
                String::new()
            } else {
                format!("({})", plant_names.join(","))
            };

            if let Ok(reply) = steal_harvest(conn, friend.gid, ids).await {
                op_limits.update(&reply.operation_limits);
                total_stolen += steal_count;
                friend_actions.push(format!("偷{}{}", steal_count, plant_names_str));
            }
        }

        // Sabotage (put weeds/insects)
        if config.automation.friend_bad {
            if !analysis.can_put_weed.is_empty() && op_limits.can_operate(OP_PUT_WEEDS) {
                let ids: Vec<i64> = analysis.can_put_weed.iter().take(1).map(|l| l.id).collect();
                if let Ok(reply) = put_weeds(conn, friend.gid, ids).await {
                    op_limits.update(&reply.operation_limits);
                    friend_actions.push("放草".to_string());
                }
            }
            if !analysis.can_put_insect.is_empty() && op_limits.can_operate(OP_PUT_INSECTS) {
                let ids: Vec<i64> = analysis.can_put_insect.iter().take(1).map(|l| l.id).collect();
                if let Ok(reply) = put_insects(conn, friend.gid, ids).await {
                    op_limits.update(&reply.operation_limits);
                    friend_actions.push("放虫".to_string());
                }
            }
        }

        // Log friend visit if any actions were taken
        if !friend_actions.is_empty() {
            logger.info("好友", "访问好友", &format!(
                "{}: {}", friend.name, friend_actions.join("/")
            )).await;
        }

        // Leave friend's farm
        let _ = leave_friend_farm(conn, friend.gid).await;
    }

    // Summary log
    if total_stolen > 0 {
        summary_parts.push(format!("偷{}", total_stolen));
    }
    if total_helped > 0 {
        summary_parts.push(format!("帮{}", total_helped));
    }
    let summary = if summary_parts.is_empty() {
        "无操作".to_string()
    } else {
        summary_parts.join("/")
    };
    logger.info("好友", "好友巡查", &format!(
        "巡查 {} 人 → {}", total_friends, summary
    )).await;

    // Sell stolen fruits
    if config.automation.sell {
        let _ = warehouse::sell_all_fruits(conn, game_config, logger).await;
    }

    Ok(())
}
