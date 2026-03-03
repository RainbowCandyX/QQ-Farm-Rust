use crate::config::constants::*;
use crate::net::connection::GameConnection;
use crate::proto::taskpb;

use anyhow::Result;

/// Get all task info
pub async fn get_task_info(conn: &GameConnection) -> Result<taskpb::TaskInfo> {
    let req = taskpb::TaskInfoRequest {};
    let reply: taskpb::TaskInfoReply = conn.rpc(TASK_SERVICE, "TaskInfo", &req).await?;
    Ok(reply.task_info.unwrap_or_default())
}

/// Claim a single task reward
pub async fn claim_task_reward(
    conn: &GameConnection,
    task_id: i64,
    do_shared: bool,
) -> Result<taskpb::ClaimTaskRewardReply> {
    let req = taskpb::ClaimTaskRewardRequest {
        id: task_id,
        do_shared,
    };
    conn.rpc(TASK_SERVICE, "ClaimTaskReward", &req).await
}

/// Claim daily/weekly activity rewards
pub async fn claim_daily_reward(
    conn: &GameConnection,
    active_type: i32,
    point_ids: Vec<i64>,
) -> Result<taskpb::ClaimDailyRewardReply> {
    let req = taskpb::ClaimDailyRewardRequest {
        r#type: active_type,
        point_ids,
    };
    conn.rpc(TASK_SERVICE, "ClaimDailyReward", &req).await
}

/// Check and claim all available tasks and rewards
pub async fn check_and_claim_tasks(conn: &GameConnection) -> Result<()> {
    let task_info = get_task_info(conn).await?;

    // Claim claimable tasks (daily + growth + main)
    let all_tasks: Vec<&taskpb::Task> = task_info
        .daily_tasks
        .iter()
        .chain(task_info.growth_tasks.iter())
        .chain(task_info.tasks.iter())
        .collect();

    for task in all_tasks {
        if !task.is_claimed && task.is_unlocked && task.progress >= task.total_progress {
            let do_shared = task.share_multiple > 1;
            match claim_task_reward(conn, task.id, do_shared).await {
                Ok(_) => {
                    tracing::info!(
                        "领取任务奖励: {} (ID:{}{})",
                        task.desc,
                        task.id,
                        if do_shared { " 已分享" } else { "" }
                    );
                }
                Err(e) => {
                    tracing::warn!("领取任务 {} 失败: {}", task.id, e);
                }
            }
        }
    }

    // Claim activity rewards (daily/weekly)
    for active in &task_info.actives {
        let claimable_ids: Vec<i64> = active
            .rewards
            .iter()
            .filter(|r| r.status == 2 && r.need_progress <= active.progress)
            .map(|r| r.point_id)
            .collect();

        if !claimable_ids.is_empty() {
            let type_name = if active.r#type == 1 { "日" } else { "周" };
            tracing::info!("领取{}活跃奖励 {} 项", type_name, claimable_ids.len());
            let _ = claim_daily_reward(conn, active.r#type, claimable_ids).await;
        }
    }

    Ok(())
}
