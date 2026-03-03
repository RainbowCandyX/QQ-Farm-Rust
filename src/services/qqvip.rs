use crate::config::constants::*;
use crate::net::connection::GameConnection;
use crate::proto::qqvippb;

use anyhow::Result;

/// Check and claim QQ VIP daily gift
pub async fn check_and_claim_vip_gift(conn: &GameConnection) -> Result<()> {
    let req = qqvippb::GetDailyGiftStatusRequest {};
    let reply: qqvippb::GetDailyGiftStatusReply =
        conn.rpc(QQVIP_SERVICE, "GetDailyGiftStatus", &req).await?;

    if reply.has_gift && reply.can_claim {
        let claim_req = qqvippb::ClaimDailyGiftRequest {};
        match conn
            .rpc::<_, qqvippb::ClaimDailyGiftReply>(QQVIP_SERVICE, "ClaimDailyGift", &claim_req)
            .await
        {
            Ok(reply) => {
                if !reply.items.is_empty() {
                    tracing::info!("领取QQ会员每日礼包 {} 项", reply.items.len());
                }
            }
            Err(e) => {
                tracing::debug!("领取VIP礼包失败: {}", e);
            }
        }
    }

    Ok(())
}
