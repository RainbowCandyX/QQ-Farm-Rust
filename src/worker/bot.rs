use crate::config::game_config::GameConfig;
use crate::net::connection::{self, GameConnection};
use crate::net::events::GameEvent;
use crate::services::{
    email, farm, friend, mall, monthcard, openserver, qqvip, share, task, warehouse,
};
use crate::store::config::AccountConfig;
use crate::util::time;
use crate::worker::logger::{BotLogger, LogEntry};
use crate::worker::status::{BotStatus, SessionStats, SharedSessionStats};

use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use tokio::time::{interval, Duration};

/// Commands sent to the bot from the runtime engine
#[derive(Debug)]
pub enum BotCommand {
    Stop,
    ConfigSync(AccountConfig),
}

/// Events emitted by the bot to the runtime engine
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum BotEvent {
    StatusUpdate(BotStatus),
    Log(LogEntry),
    Stopped(String), // account_id
}

pub struct Bot {
    pub account_id: String,
    code: String,
    platform: String,
    config: Arc<RwLock<AccountConfig>>,
    game_config: Arc<GameConfig>,
    event_tx: mpsc::Sender<BotEvent>,
    logger: BotLogger,
    stats: SharedSessionStats,
    friends_cache: Arc<RwLock<std::collections::HashMap<String, serde_json::Value>>>,
    connections: Arc<RwLock<std::collections::HashMap<String, crate::net::connection::GameConnection>>>,
}

impl Bot {
    pub fn new(
        account_id: String,
        code: String,
        platform: String,
        config: AccountConfig,
        game_config: Arc<GameConfig>,
        event_tx: mpsc::Sender<BotEvent>,
        friends_cache: Arc<RwLock<std::collections::HashMap<String, serde_json::Value>>>,
        connections: Arc<RwLock<std::collections::HashMap<String, crate::net::connection::GameConnection>>>,
    ) -> Self {
        // Create a log channel that forwards LogEntry to BotEvent::Log
        let (log_tx, mut log_rx) = mpsc::channel::<LogEntry>(256);
        let event_tx_clone = event_tx.clone();
        tokio::spawn(async move {
            while let Some(entry) = log_rx.recv().await {
                let _ = event_tx_clone.send(BotEvent::Log(entry)).await;
            }
        });

        let logger = BotLogger::new(log_tx, account_id.clone());

        Self {
            account_id,
            code,
            platform,
            config: Arc::new(RwLock::new(config)),
            game_config,
            event_tx,
            logger,
            stats: Arc::new(RwLock::new(SessionStats::default())),
            friends_cache,
            connections,
        }
    }

    /// Send a log entry to both tracing and the panel WebSocket
    async fn log(&self, tag: &str, msg: &str) {
        self.logger.info(tag, tag, msg).await;
    }

    async fn log_warn(&self, tag: &str, msg: &str) {
        self.logger.warn(tag, tag, msg).await;
    }

    /// Run the bot until stopped
    #[allow(unused_assignments)]
    pub async fn run(self, mut cmd_rx: mpsc::Receiver<BotCommand>) {
        let account_id = self.account_id.clone();
        self.log("系统", "正在连接...").await;

        // Connect to game server
        let conn = match connection::connect(&self.code, &self.platform).await {
            Ok(conn) => conn,
            Err(e) => {
                self.log_warn("系统", &format!("连接失败: {}", e)).await;
                let _ = self
                    .event_tx
                    .send(BotEvent::Stopped(account_id.clone()))
                    .await;
                return;
            }
        };

        // Initialize session stats
        {
            let state = conn.user_state.read().await;
            let mut stats = self.stats.write().await;
            stats.initial_gold = state.gold;
            stats.initial_exp = state.exp;
            stats.initial_coupon = state.coupon;
            stats.start_time = time::server_time_sec();
        }

        // Subscribe to game events
        let mut game_events = conn.subscribe_events();

        {
            let state = conn.user_state.read().await;
            self.log("系统", &format!("登录成功: {} Lv.{}", state.name, state.level)).await;
        }

        // Register connection for direct API access
        self.connections.write().await.insert(self.account_id.clone(), conn.clone());

        // Run daily routine on login
        let config = self.config.read().await.clone();
        self.run_daily_routine(&conn, &config).await;

        // Create farm and friend interval tickers
        let farm_interval_secs = config.intervals.farm.max(1);
        let friend_interval_secs = config.intervals.friend.max(1);
        let mut farm_ticker = interval(Duration::from_secs(farm_interval_secs));
        let mut friend_ticker = interval(Duration::from_secs(friend_interval_secs));
        let mut status_ticker = interval(Duration::from_secs(3));
        let mut daily_ticker = interval(Duration::from_secs(30));

        let mut op_limits = friend::OperationLimits::default();
        let mut last_daily_date = String::new();

        // Track farm/friend running state to prevent overlap
        let mut farm_running = false;
        let mut friend_running = false;

        loop {
            tokio::select! {
                // Commands from runtime engine
                cmd = cmd_rx.recv() => {
                    match cmd {
                        Some(BotCommand::Stop) | None => {
                            self.log("系统", "停止").await;
                            conn.shutdown().await;
                            break;
                        }
                        Some(BotCommand::ConfigSync(new_config)) => {
                            self.log("系统", "配置已更新").await;
                            *self.config.write().await = new_config;
                        }
                    }
                }

                // Game server events
                event = game_events.recv() => {
                    if let Ok(event) = event {
                        match event {
                            GameEvent::Kickout { reason: _, message } => {
                                self.log_warn("系统", &format!("被踢下线: {}", message)).await;
                                break;
                            }
                            GameEvent::LandsChanged { lands, .. } => {
                                // Trigger immediate farm check if push enabled
                                let config = self.config.read().await;
                                if config.automation.farm && config.automation.farm_push {
                                    drop(config);
                                    self.logger.info("农场", "土地推送", &format!("收到推送: {}块土地变化，检查中...", lands.len())).await;
                                    let config = self.config.read().await.clone();
                                    let _ = farm::check_farm(&conn, &self.game_config, &config, &self.logger).await;
                                    // Auto-sell after push farm check
                                    if config.automation.sell {
                                        let _ = warehouse::sell_all_fruits(&conn, &self.game_config, &self.logger).await;
                                    }
                                }
                            }
                            GameEvent::Disconnected => {
                                self.log_warn("系统", "连接断开").await;
                                break;
                            }
                            _ => {}
                        }
                    }
                }

                // Farm tick
                _ = farm_ticker.tick() => {
                    if farm_running {
                        continue;
                    }
                    let config = self.config.read().await.clone();
                    if config.automation.farm {
                        farm_running = true;
                        if let Err(e) = farm::check_farm(&conn, &self.game_config, &config, &self.logger).await {
                            self.log_warn("农场", &format!("检查失败: {}", e)).await;
                        }
                        // Auto-sell after harvest
                        if config.automation.sell {
                            let _ = warehouse::sell_all_fruits(&conn, &self.game_config, &self.logger).await;
                        }
                        // Check tasks
                        if config.automation.task {
                            let _ = task::check_and_claim_tasks(&conn).await;
                        }
                        // Auto-open fertilizer gifts (only if fertilizer mode is not "none")
                        if config.automation.fertilizer_gift && config.automation.fertilizer != "none" {
                            let _ = warehouse::auto_open_fertilizer_gift_packs(&conn, &self.game_config, &self.logger).await;
                        }
                        farm_running = false;
                    }
                }

                // Friend tick
                _ = friend_ticker.tick() => {
                    if friend_running {
                        continue;
                    }
                    let config = self.config.read().await.clone();
                    if config.automation.friend {
                        friend_running = true;
                        // Pre-fetch and cache friends list before the potentially long check cycle
                        let prefetched = match friend::get_all_friends(&conn).await {
                            Ok(friends) => {
                                if let Ok(data) = serde_json::to_value(&friends) {
                                    self.friends_cache.write().await.insert(self.account_id.clone(), data);
                                }
                                Some(friends)
                            }
                            Err(_) => None,
                        };
                        if let Err(e) = friend::check_friends(&conn, &self.game_config, &config, &mut op_limits, &self.logger, prefetched).await {
                            self.log_warn("好友", &format!("检查失败: {}", e)).await;
                        }
                        friend_running = false;
                    }
                }

                // Status broadcast
                _ = status_ticker.tick() => {
                    let state = conn.user_state.read().await;
                    let stats = self.stats.read().await;
                    let status = BotStatus {
                        account_id: account_id.clone(),
                        connected: true,
                        name: state.name.clone(),
                        level: state.level,
                        gold: state.gold,
                        exp: state.exp,
                        coupon: state.coupon,
                        session_exp_gained: state.exp - stats.initial_exp,
                        session_gold_gained: state.gold - stats.initial_gold,
                        uptime: time::server_time_sec() - stats.start_time,
                    };
                    let _ = self.event_tx.send(BotEvent::StatusUpdate(status)).await;
                }

                // Daily routine check
                _ = daily_ticker.tick() => {
                    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
                    if today != last_daily_date {
                        last_daily_date = today;
                        let config = self.config.read().await.clone();
                        self.run_daily_routine(&conn, &config).await;
                        // Reset friend operation limits on new day
                        op_limits = friend::OperationLimits::default();
                    }
                }
            }
        }

        let _ = self
            .event_tx
            .send(BotEvent::Stopped(account_id))
            .await;
    }

    async fn run_daily_routine(&self, conn: &GameConnection, config: &AccountConfig) {
        self.log("日常", "开始执行日常任务").await;
        if config.automation.email {
            if let Err(e) = email::check_and_claim_emails(conn).await {
                self.log_warn("邮件", &format!("领取失败: {}", e)).await;
            }
        }
        if config.automation.share_reward {
            if let Err(e) = share::check_and_claim_share(conn).await {
                self.log_warn("分享", &format!("领取失败: {}", e)).await;
            }
        }
        if config.automation.month_card {
            if let Err(e) = monthcard::check_and_claim_month_card(conn).await {
                self.log_warn("月卡", &format!("领取失败: {}", e)).await;
            }
        }
        if config.automation.vip_gift {
            if let Err(e) = qqvip::check_and_claim_vip_gift(conn).await {
                self.log_warn("VIP", &format!("领取失败: {}", e)).await;
            }
        }
        if config.automation.open_server_gift {
            if let Err(e) = openserver::check_and_claim_red_packets(conn).await {
                self.log_warn("开服", &format!("领取失败: {}", e)).await;
            }
        }
        if config.automation.free_gifts {
            if let Err(e) = mall::claim_free_gifts(conn).await {
                self.log_warn("商城", &format!("领取失败: {}", e)).await;
            }
        }
        self.log("日常", "日常任务执行完毕").await;
    }
}
