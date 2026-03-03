use tokio::sync::mpsc;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub ts: i64,
    pub time: String,
    pub tag: String,
    pub msg: String,
    pub module: String,
    pub event: String,
    pub account_id: String,
}

/// A logger that sends log entries to both tracing output and the WebSocket panel.
/// Can be passed to service functions so they can produce user-visible logs.
#[derive(Clone)]
pub struct BotLogger {
    tx: mpsc::Sender<LogEntry>,
    pub account_id: String,
}

impl BotLogger {
    pub fn new(tx: mpsc::Sender<LogEntry>, account_id: String) -> Self {
        Self { tx, account_id }
    }

    pub async fn info(&self, module: &str, tag: &str, msg: &str) {
        tracing::info!("[{}] [{}] {}", self.account_id, tag, msg);
        let now = chrono::Utc::now();
        let entry = LogEntry {
            ts: now.timestamp_millis(),
            time: now.to_rfc3339(),
            tag: tag.to_string(),
            msg: msg.to_string(),
            module: module.to_string(),
            event: String::new(),
            account_id: self.account_id.clone(),
        };
        let _ = self.tx.send(entry).await;
    }

    pub async fn warn(&self, module: &str, tag: &str, msg: &str) {
        tracing::warn!("[{}] [{}] {}", self.account_id, tag, msg);
        let now = chrono::Utc::now();
        let entry = LogEntry {
            ts: now.timestamp_millis(),
            time: now.to_rfc3339(),
            tag: tag.to_string(),
            msg: msg.to_string(),
            module: module.to_string(),
            event: String::new(),
            account_id: self.account_id.clone(),
        };
        let _ = self.tx.send(entry).await;
    }
}
