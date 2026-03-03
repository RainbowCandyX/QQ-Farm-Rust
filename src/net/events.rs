use crate::proto::{friendpb, plantpb, taskpb, userpb};

/// Events pushed from the game server
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum GameEvent {
    /// Server kicked us offline
    Kickout {
        reason: i64,
        message: String,
    },
    /// Farm lands changed (weeds/insects/stolen)
    LandsChanged {
        lands: Vec<plantpb::LandInfo>,
        host_gid: i64,
    },
    /// Items changed (gold/exp/coupon/items)
    ItemNotify {
        changes: Vec<ItemChange>,
    },
    /// Basic info changed (level up, gold change)
    BasicNotify {
        basic: userpb::BasicInfo,
    },
    /// Friend application received
    FriendApplicationReceived {
        applications: Vec<friendpb::Application>,
    },
    /// Friend added
    FriendAdded {
        friends: Vec<friendpb::GameFriend>,
    },
    /// Task info changed
    TaskInfoNotify {
        task_info: taskpb::TaskInfo,
    },
    /// WebSocket error
    WsError {
        code: u16,
        message: String,
    },
    /// Connection closed
    Disconnected,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ItemChange {
    pub id: i64,
    pub count: i64,
    pub delta: i64,
}
