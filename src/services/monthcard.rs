use crate::config::constants::*;
use crate::net::connection::GameConnection;
use crate::proto::mallpb;

use anyhow::Result;

/// Check and claim month card rewards
pub async fn check_and_claim_month_card(conn: &GameConnection) -> Result<()> {
    let req = mallpb::GetMonthCardInfosRequest {};
    let reply: mallpb::GetMonthCardInfosReply =
        conn.rpc(MALL_SERVICE, "GetMonthCardInfos", &req).await?;

    for info in &reply.infos {
        if info.can_claim {
            let claim_req = mallpb::ClaimMonthCardRewardRequest {
                goods_id: info.goods_id,
            };
            match conn
                .rpc::<_, mallpb::ClaimMonthCardRewardReply>(
                    MALL_SERVICE,
                    "ClaimMonthCardReward",
                    &claim_req,
                )
                .await
            {
                Ok(reply) => {
                    if !reply.items.is_empty() {
                        tracing::info!("领取月卡奖励 (ID:{}) {} 项", info.goods_id, reply.items.len());
                    }
                }
                Err(e) => {
                    tracing::debug!("领取月卡 {} 失败: {}", info.goods_id, e);
                }
            }
        }
    }

    Ok(())
}
