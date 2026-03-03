/// Game server WebSocket URL
pub const SERVER_URL: &str = "wss://gate-obt.nqf.qq.com/prod/ws";

/// Client version string sent in login and heartbeat
pub const CLIENT_VERSION: &str = "1.6.0.8_20251224";

/// Heartbeat interval in seconds
pub const HEARTBEAT_INTERVAL_SECS: u64 = 25;

/// Default request timeout in seconds
pub const REQUEST_TIMEOUT_SECS: u64 = 10;

/// Default admin port
pub const DEFAULT_ADMIN_PORT: u16 = 3000;

/// Default admin password
pub const DEFAULT_ADMIN_PASSWORD: &str = "admin";

/// Max logs kept in memory per worker
#[allow(dead_code)]
pub const MAX_LOGS_PER_WORKER: usize = 1000;

/// Max logs kept globally
#[allow(dead_code)]
pub const MAX_GLOBAL_LOGS: usize = 2000;

// ============ Protobuf Service Names ============

pub const USER_SERVICE: &str = "gamepb.userpb.UserService";
pub const PLANT_SERVICE: &str = "gamepb.plantpb.PlantService";
pub const FRIEND_SERVICE: &str = "gamepb.friendpb.FriendService";
pub const VISIT_SERVICE: &str = "gamepb.visitpb.VisitService";
pub const SHOP_SERVICE: &str = "gamepb.shoppb.ShopService";
pub const MALL_SERVICE: &str = "gamepb.mallpb.MallService";
pub const TASK_SERVICE: &str = "gamepb.taskpb.TaskService";
pub const EMAIL_SERVICE: &str = "gamepb.emailpb.EmailService";
pub const ITEM_SERVICE: &str = "gamepb.itempb.ItemService";
pub const QQVIP_SERVICE: &str = "gamepb.qqvippb.QQVipService";
pub const SHARE_SERVICE: &str = "gamepb.sharepb.ShareService";
#[allow(dead_code)]
pub const ILLUSTRATED_SERVICE: &str = "gamepb.illustratedpb.IllustratedService";
pub const RED_PACKET_SERVICE: &str = "gamepb.redpacketpb.RedPacketService";

// ============ Plant Phase ============

pub const PHASE_UNKNOWN: i32 = 0;
#[allow(dead_code)]
pub const PHASE_SEED: i32 = 1;
#[allow(dead_code)]
pub const PHASE_GERMINATION: i32 = 2;
#[allow(dead_code)]
pub const PHASE_SMALL_LEAVES: i32 = 3;
#[allow(dead_code)]
pub const PHASE_LARGE_LEAVES: i32 = 4;
#[allow(dead_code)]
pub const PHASE_BLOOMING: i32 = 5;
pub const PHASE_MATURE: i32 = 6;
pub const PHASE_DEAD: i32 = 7;

#[allow(dead_code)]
pub fn phase_name(phase: i32) -> &'static str {
    match phase {
        PHASE_SEED => "种子",
        PHASE_GERMINATION => "发芽",
        PHASE_SMALL_LEAVES => "小叶子",
        PHASE_LARGE_LEAVES => "大叶子",
        PHASE_BLOOMING => "开花",
        PHASE_MATURE => "成熟",
        PHASE_DEAD => "枯萎",
        _ => "未知",
    }
}

// ============ Operation Limit IDs ============

/// Help friend water
pub const OP_HELP_WATER: i64 = 10001;
/// Help friend kill insects
pub const OP_HELP_INSECT: i64 = 10002;
/// Help friend remove weeds
pub const OP_HELP_WEED: i64 = 10003;
/// Steal crops
pub const OP_STEAL: i64 = 10004;
/// Put insects
pub const OP_PUT_INSECTS: i64 = 10005;
/// Put weeds
pub const OP_PUT_WEEDS: i64 = 10006;

// ============ Item IDs ============

/// Gold coins
pub const ITEM_GOLD: i64 = 1001;
pub const ITEM_GOLD_ALT: i64 = 1;
/// Coupons (points)
#[allow(dead_code)]
pub const ITEM_COUPON: i64 = 1002;
/// Experience
#[allow(dead_code)]
pub const ITEM_EXP: i64 = 1101;
/// Normal fertilizer container
pub const ITEM_NORMAL_FERT: i64 = 1011;
/// Organic fertilizer container
pub const ITEM_ORGANIC_FERT: i64 = 1012;

// ============ Shop Types ============

#[allow(dead_code)]
pub const SHOP_TYPE_PROPS: i32 = 1;
pub const SHOP_TYPE_SEEDS: i32 = 2;
#[allow(dead_code)]
pub const SHOP_TYPE_PETS: i32 = 3;

// ============ Default Intervals ============

#[allow(dead_code)]
pub const DEFAULT_FARM_INTERVAL: u64 = 2;
#[allow(dead_code)]
pub const DEFAULT_FRIEND_INTERVAL: u64 = 10;
