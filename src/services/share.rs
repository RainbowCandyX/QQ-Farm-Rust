use crate::config::constants::*;
use crate::net::connection::GameConnection;
use crate::proto::sharepb;

use anyhow::Result;

/// Check and claim share rewards
pub async fn check_and_claim_share(conn: &GameConnection) -> Result<()> {
    // Check if we can share
    let check_req = sharepb::CheckCanShareRequest {};
    let check_reply: sharepb::CheckCanShareReply =
        conn.rpc(SHARE_SERVICE, "CheckCanShare", &check_req).await?;

    if !check_reply.can_share {
        return Ok(());
    }

    // Report share
    let report_req = sharepb::ReportShareRequest { shared: true };
    let _: sharepb::ReportShareReply =
        conn.rpc(SHARE_SERVICE, "ReportShare", &report_req).await?;

    // Claim share reward
    let claim_req = sharepb::ClaimShareRewardRequest { claimed: true };
    match conn
        .rpc::<_, sharepb::ClaimShareRewardReply>(SHARE_SERVICE, "ClaimShareReward", &claim_req)
        .await
    {
        Ok(reply) => {
            if reply.success && reply.has_reward {
                tracing::info!("领取分享奖励 {} 项", reply.items.len());
            }
        }
        Err(e) => {
            tracing::debug!("领取分享奖励失败: {}", e);
        }
    }

    Ok(())
}
