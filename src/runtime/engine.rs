use crate::config::game_config::GameConfig;
use crate::net::connection::GameConnection;
use crate::store::accounts::AccountsManager;
use crate::store::config::SharedStore;
use crate::worker::bot::{Bot, BotCommand, BotEvent};
use crate::worker::status::BotStatus;

use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, RwLock};

/// Running bot instance
#[allow(dead_code)]
struct RunningBot {
    cmd_tx: mpsc::Sender<BotCommand>,
    handle: tokio::task::JoinHandle<()>,
}

/// Manages multiple bot instances
pub struct RuntimeEngine {
    store: SharedStore,
    accounts: Arc<RwLock<AccountsManager>>,
    game_config: Arc<GameConfig>,
    bots: Arc<RwLock<HashMap<String, RunningBot>>>,
    /// Channel for bot events (status updates, logs, etc.)
    pub bot_event_tx: mpsc::Sender<BotEvent>,
    pub bot_event_rx: Arc<RwLock<mpsc::Receiver<BotEvent>>>,
    /// Channel for broadcasting status to web clients
    pub panel_tx: broadcast::Sender<BotEvent>,
    /// Latest status per account
    pub statuses: Arc<RwLock<HashMap<String, BotStatus>>>,
    /// Log buffer
    pub logs: Arc<RwLock<Vec<crate::worker::logger::LogEntry>>>,
    /// Cached friend lists per account (updated by bots, read by API)
    pub friends_cache: Arc<RwLock<HashMap<String, serde_json::Value>>>,
    /// Active game connections per account (for direct API queries)
    pub connections: Arc<RwLock<HashMap<String, GameConnection>>>,
}

impl RuntimeEngine {
    pub fn new(
        store: SharedStore,
        accounts: Arc<RwLock<AccountsManager>>,
        game_config: Arc<GameConfig>,
    ) -> Self {
        let (bot_event_tx, bot_event_rx) = mpsc::channel(256);
        let (panel_tx, _) = broadcast::channel(256);

        Self {
            store,
            accounts,
            game_config,
            bots: Arc::new(RwLock::new(HashMap::new())),
            bot_event_tx,
            bot_event_rx: Arc::new(RwLock::new(bot_event_rx)),
            panel_tx,
            statuses: Arc::new(RwLock::new(HashMap::new())),
            logs: Arc::new(RwLock::new(Vec::new())),
            friends_cache: Arc::new(RwLock::new(HashMap::new())),
            connections: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Start the event processing loop
    pub async fn start_event_loop(self: Arc<Self>) {
        let engine = self.clone();
        tokio::spawn(async move {
            let mut rx = engine.bot_event_rx.write().await;
            while let Some(event) = rx.recv().await {
                match &event {
                    BotEvent::StatusUpdate(status) => {
                        engine
                            .statuses
                            .write()
                            .await
                            .insert(status.account_id.clone(), status.clone());
                    }
                    BotEvent::Log(entry) => {
                        let mut logs = engine.logs.write().await;
                        logs.push(entry.clone());
                        if logs.len() > 2000 {
                            logs.drain(0..500);
                        }
                    }
                    BotEvent::Stopped(account_id) => {
                        engine.bots.write().await.remove(account_id);
                        engine.statuses.write().await.remove(account_id);
                        engine.connections.write().await.remove(account_id);
                        tracing::info!("Bot {} stopped and cleaned up", account_id);
                    }
                }
                // Broadcast to panel
                let _ = engine.panel_tx.send(event);
            }
        });
    }

    /// Start a bot for the given account
    pub async fn start_bot(&self, account_id: &str) -> Result<()> {
        // Check if already running
        if self.bots.read().await.contains_key(account_id) {
            return Err(anyhow::anyhow!("Bot {} is already running", account_id));
        }

        // Get account info
        let accounts = self.accounts.read().await;
        let account = accounts
            .get_account(account_id)
            .ok_or_else(|| anyhow::anyhow!("Account {} not found", account_id))?
            .clone();
        drop(accounts);

        // Get config
        let config = {
            let store = self.store.read().await;
            store.get_account_config(account_id)
        };

        let (cmd_tx, cmd_rx) = mpsc::channel(32);

        let bot = Bot::new(
            account_id.to_string(),
            account.code.clone(),
            account.platform.clone(),
            config,
            self.game_config.clone(),
            self.bot_event_tx.clone(),
            self.friends_cache.clone(),
            self.connections.clone(),
        );

        let handle = tokio::spawn(async move {
            bot.run(cmd_rx).await;
        });

        self.bots.write().await.insert(
            account_id.to_string(),
            RunningBot {
                cmd_tx,
                handle,
            },
        );

        tracing::info!("Started bot for account {}", account_id);
        Ok(())
    }

    /// Stop a bot
    pub async fn stop_bot(&self, account_id: &str) -> Result<()> {
        let bots = self.bots.read().await;
        if let Some(bot) = bots.get(account_id) {
            let _ = bot.cmd_tx.send(BotCommand::Stop).await;
            Ok(())
        } else {
            Err(anyhow::anyhow!("Bot {} is not running", account_id))
        }
    }

    /// Check if a bot is running
    pub async fn is_running(&self, account_id: &str) -> bool {
        self.bots.read().await.contains_key(account_id)
    }

    /// Send a command to a running bot
    pub async fn send_command(&self, account_id: &str, cmd: BotCommand) -> Result<()> {
        let bots = self.bots.read().await;
        if let Some(bot) = bots.get(account_id) {
            bot.cmd_tx
                .send(cmd)
                .await
                .map_err(|_| anyhow::anyhow!("Failed to send command to bot {}", account_id))?;
            Ok(())
        } else {
            Err(anyhow::anyhow!("Bot {} is not running", account_id))
        }
    }

    /// Broadcast config update to a running bot
    pub async fn sync_config(&self, account_id: &str) -> Result<()> {
        let config = {
            let store = self.store.read().await;
            store.get_account_config(account_id)
        };
        self.send_command(account_id, BotCommand::ConfigSync(config))
            .await
    }

    /// Get a clone of the game connection for an account (for direct API queries)
    pub async fn get_connection(&self, account_id: &str) -> Option<GameConnection> {
        self.connections.read().await.get(account_id).cloned()
    }

    /// Auto-start all enabled accounts
    pub async fn auto_start(&self) {
        let accounts = self.accounts.read().await;
        let enabled: Vec<String> = accounts
            .list_enabled()
            .iter()
            .map(|a| a.id.clone())
            .collect();
        drop(accounts);

        for id in enabled {
            if let Err(e) = self.start_bot(&id).await {
                tracing::error!("Failed to auto-start bot {}: {}", id, e);
            }
        }
    }
}
