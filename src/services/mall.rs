use crate::config::constants::*;
use crate::net::connection::GameConnection;
use crate::proto::mallpb;

use anyhow::Result;

/// Claim free mall gifts
pub async fn claim_free_gifts(conn: &GameConnection) -> Result<()> {
    // Get mall list for common slot types
    for slot_type in [1, 2, 3] {
        let req = mallpb::GetMallListBySlotTypeRequest { slot_type };
        let reply: mallpb::GetMallListBySlotTypeResponse =
            conn.rpc(MALL_SERVICE, "GetMallListBySlotType", &req).await?;

        // Try to parse each goods item to find free ones
        for goods_bytes in &reply.goods_list {
            if let Ok(goods) = prost::Message::decode(goods_bytes.as_slice()) {
                let goods: mallpb::MallGoods = goods;
                if goods.is_free {
                    let purchase_req = mallpb::PurchaseRequest {
                        goods_id: goods.goods_id,
                        count: 1,
                    };
                    match conn
                        .rpc::<_, mallpb::PurchaseResponse>(MALL_SERVICE, "Purchase", &purchase_req)
                        .await
                    {
                        Ok(_) => {
                            tracing::info!("领取免费商城礼物: {}", goods.name);
                        }
                        Err(e) => {
                            tracing::debug!("领取商城 {} 失败: {}", goods.name, e);
                        }
                    }
                }
            }
        }
    }

    Ok(())
}
