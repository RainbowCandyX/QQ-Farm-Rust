use crate::config::constants::*;
use crate::net::connection::GameConnection;
use crate::proto::shoppb;

use anyhow::Result;

/// Get the seed shop goods list
pub async fn get_seed_shop(conn: &GameConnection) -> Result<Vec<shoppb::GoodsInfo>> {
    // First get shop profiles to find seed shop ID
    let profiles_req = shoppb::ShopProfilesRequest {};
    let profiles: shoppb::ShopProfilesReply = conn.rpc(SHOP_SERVICE, "ShopProfiles", &profiles_req).await?;

    let seed_shop = profiles
        .shop_profiles
        .iter()
        .find(|p| p.shop_type == SHOP_TYPE_SEEDS);

    let shop_id = match seed_shop {
        Some(s) => s.shop_id,
        None => return Ok(vec![]),
    };

    let info_req = shoppb::ShopInfoRequest { shop_id };
    let info: shoppb::ShopInfoReply = conn.rpc(SHOP_SERVICE, "ShopInfo", &info_req).await?;

    Ok(info.goods_list)
}

/// Buy goods from shop
pub async fn buy_goods(conn: &GameConnection, goods_id: i64, num: i64) -> Result<shoppb::BuyGoodsReply> {
    let req = shoppb::BuyGoodsRequest {
        goods_id,
        num,
        price: 0, // Server will use the actual price
    };
    conn.rpc(SHOP_SERVICE, "BuyGoods", &req).await
}
