use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Session statistics tracked per bot
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStats {
    pub initial_gold: i64,
    pub initial_exp: i64,
    pub initial_coupon: i64,
    pub gold_gained: i64,
    pub exp_gained: i64,
    pub coupon_gained: i64,
    pub operations: HashMap<String, u64>,
    pub start_time: i64,
}

#[allow(dead_code)]
impl SessionStats {
    pub fn record_operation(&mut self, op: &str, count: u64) {
        *self.operations.entry(op.to_string()).or_default() += count;
    }

    pub fn update_gains(&mut self, gold: i64, exp: i64, coupon: i64) {
        self.gold_gained = gold - self.initial_gold;
        self.exp_gained = exp - self.initial_exp;
        self.coupon_gained = coupon - self.initial_coupon;
    }
}

pub type SharedSessionStats = Arc<RwLock<SessionStats>>;

/// Status report sent to the panel
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotStatus {
    pub account_id: String,
    pub connected: bool,
    pub name: String,
    pub level: i64,
    pub gold: i64,
    pub exp: i64,
    pub coupon: i64,
    pub session_exp_gained: i64,
    pub session_gold_gained: i64,
    pub uptime: i64,
}
