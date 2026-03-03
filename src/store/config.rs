use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationConfig {
    #[serde(default = "bool_true")]
    pub farm: bool,
    #[serde(default = "bool_true")]
    pub farm_push: bool,
    #[serde(default)]
    pub land_upgrade: bool,
    #[serde(default = "bool_true")]
    pub friend: bool,
    #[serde(default)]
    pub friend_help_exp_limit: bool,
    #[serde(default = "bool_true")]
    pub friend_steal: bool,
    #[serde(default = "bool_true")]
    pub friend_help: bool,
    #[serde(default)]
    pub friend_bad: bool,
    #[serde(default = "bool_true")]
    pub task: bool,
    #[serde(default = "bool_true")]
    pub email: bool,
    #[serde(default = "bool_true")]
    pub fertilizer_gift: bool,
    #[serde(default)]
    pub fertilizer_buy: bool,
    #[serde(default = "bool_true")]
    pub free_gifts: bool,
    #[serde(default = "bool_true")]
    pub share_reward: bool,
    #[serde(default = "bool_true")]
    pub vip_gift: bool,
    #[serde(default = "bool_true")]
    pub month_card: bool,
    #[serde(default = "bool_true")]
    pub open_server_gift: bool,
    #[serde(default = "bool_true")]
    pub sell: bool,
    #[serde(default = "default_fertilizer_mode")]
    pub fertilizer: String,
}

fn bool_true() -> bool {
    true
}

fn default_fertilizer_mode() -> String {
    "none".to_string()
}

impl Default for AutomationConfig {
    fn default() -> Self {
        Self {
            farm: true,
            farm_push: true,
            land_upgrade: false,
            friend: true,
            friend_help_exp_limit: false,
            friend_steal: true,
            friend_help: true,
            friend_bad: false,
            task: true,
            email: true,
            fertilizer_gift: true,
            fertilizer_buy: false,
            free_gifts: true,
            share_reward: true,
            vip_gift: true,
            month_card: true,
            open_server_gift: true,
            sell: true,
            fertilizer: "none".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntervalConfig {
    #[serde(default = "default_farm_interval")]
    pub farm: u64,
    #[serde(default = "default_friend_interval")]
    pub friend: u64,
    #[serde(default = "default_farm_interval")]
    pub farm_min: u64,
    #[serde(default = "default_farm_interval")]
    pub farm_max: u64,
    #[serde(default = "default_friend_interval")]
    pub friend_min: u64,
    #[serde(default = "default_friend_interval")]
    pub friend_max: u64,
}

fn default_farm_interval() -> u64 {
    2
}

fn default_friend_interval() -> u64 {
    10
}

impl Default for IntervalConfig {
    fn default() -> Self {
        Self {
            farm: 2,
            friend: 10,
            farm_min: 2,
            farm_max: 2,
            friend_min: 10,
            friend_max: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendQuietHours {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_quiet_start")]
    pub start: String,
    #[serde(default = "default_quiet_end")]
    pub end: String,
}

fn default_quiet_start() -> String {
    "23:00".to_string()
}

fn default_quiet_end() -> String {
    "07:00".to_string()
}

impl Default for FriendQuietHours {
    fn default() -> Self {
        Self {
            enabled: false,
            start: "23:00".to_string(),
            end: "07:00".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountConfig {
    #[serde(default)]
    pub automation: AutomationConfig,
    #[serde(default = "default_planting_strategy")]
    pub planting_strategy: String,
    #[serde(default)]
    pub preferred_seed_id: i64,
    #[serde(default)]
    pub intervals: IntervalConfig,
    #[serde(default)]
    pub friend_quiet_hours: FriendQuietHours,
    #[serde(default)]
    pub friend_blacklist: Vec<i64>,
}

fn default_planting_strategy() -> String {
    "preferred".to_string()
}

impl Default for AccountConfig {
    fn default() -> Self {
        Self {
            automation: AutomationConfig::default(),
            planting_strategy: "preferred".to_string(),
            preferred_seed_id: 0,
            intervals: IntervalConfig::default(),
            friend_quiet_hours: FriendQuietHours::default(),
            friend_blacklist: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiConfig {
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_theme() -> String {
    "dark".to_string()
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OfflineReminderConfig {
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub relogin_url_mode: String,
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub msg: String,
    #[serde(default = "default_offline_delete_sec")]
    pub offline_delete_sec: u64,
}

fn default_offline_delete_sec() -> u64 {
    120
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalStore {
    #[serde(default)]
    pub account_configs: HashMap<String, AccountConfig>,
    #[serde(default)]
    pub default_account_config: AccountConfig,
    #[serde(default)]
    pub ui: UiConfig,
    #[serde(default)]
    pub offline_reminder: OfflineReminderConfig,
    #[serde(default)]
    pub admin_password_hash: String,
}

impl Default for GlobalStore {
    fn default() -> Self {
        Self {
            account_configs: HashMap::new(),
            default_account_config: AccountConfig::default(),
            ui: UiConfig::default(),
            offline_reminder: OfflineReminderConfig::default(),
            admin_password_hash: String::new(),
        }
    }
}

pub type SharedStore = Arc<RwLock<StoreManager>>;

pub struct StoreManager {
    pub store: GlobalStore,
    file_path: PathBuf,
}

impl StoreManager {
    pub fn load(data_dir: &Path) -> Result<Self> {
        let file_path = data_dir.join("store.json");
        let store = if file_path.exists() {
            let content = std::fs::read_to_string(&file_path)?;
            serde_json::from_str(&content)?
        } else {
            GlobalStore::default()
        };
        Ok(Self { store, file_path })
    }

    pub fn save(&self) -> Result<()> {
        let tmp_path = self.file_path.with_extension("json.tmp");
        let content = serde_json::to_string_pretty(&self.store)?;
        std::fs::write(&tmp_path, &content)?;
        std::fs::rename(&tmp_path, &self.file_path)?;
        Ok(())
    }

    pub fn get_account_config(&self, account_id: &str) -> AccountConfig {
        self.store
            .account_configs
            .get(account_id)
            .cloned()
            .unwrap_or_else(|| self.store.default_account_config.clone())
    }

    pub fn set_account_config(&mut self, account_id: &str, config: AccountConfig) -> Result<()> {
        self.store
            .account_configs
            .insert(account_id.to_string(), config);
        self.save()
    }

    #[allow(dead_code)]
    pub fn is_automation_on(&self, account_id: &str, key: &str) -> bool {
        let config = self.get_account_config(account_id);
        match key {
            "farm" => config.automation.farm,
            "farm_push" => config.automation.farm_push,
            "land_upgrade" => config.automation.land_upgrade,
            "friend" => config.automation.friend,
            "friend_help_exp_limit" => config.automation.friend_help_exp_limit,
            "friend_steal" => config.automation.friend_steal,
            "friend_help" => config.automation.friend_help,
            "friend_bad" => config.automation.friend_bad,
            "task" => config.automation.task,
            "email" => config.automation.email,
            "fertilizer_gift" => config.automation.fertilizer_gift,
            "fertilizer_buy" => config.automation.fertilizer_buy,
            "free_gifts" => config.automation.free_gifts,
            "share_reward" => config.automation.share_reward,
            "vip_gift" => config.automation.vip_gift,
            "month_card" => config.automation.month_card,
            "open_server_gift" => config.automation.open_server_gift,
            "sell" => config.automation.sell,
            _ => false,
        }
    }
}
