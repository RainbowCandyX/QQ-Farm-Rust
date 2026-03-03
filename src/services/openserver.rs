use crate::config::constants::*;
use crate::net::connection::GameConnection;
use crate::proto::redpacketpb;

use anyhow::Result;

/// Check and claim open server red packets
pub async fn check_and_claim_red_packets(conn: &GameConnection) -> Result<()> {
    let req = redpacketpb::GetTodayClaimStatusRequest {};
    let reply: redpacketpb::GetTodayClaimStatusReply =
        conn.rpc(RED_PACKET_SERVICE, "GetTodayClaimStatus", &req).await?;

    for info in &reply.infos {
        if info.can_claim {
            let claim_req = redpacketpb::ClaimRedPacketRequest { id: info.id };
            match conn
                .rpc::<_, redpacketpb::ClaimRedPacketReply>(
                    RED_PACKET_SERVICE,
                    "ClaimRedPacket",
                    &claim_req,
                )
                .await
            {
                Ok(reply) => {
                    if let Some(_item) = &reply.item {
                        tracing::info!("领取开服红包 (ID:{}) 获得物品", info.id);
                    }
                }
                Err(e) => {
                    tracing::debug!("领取红包 {} 失败: {}", info.id, e);
                }
            }
        }
    }

    Ok(())
}
