use crate::store::config::OfflineReminderConfig;
use anyhow::Result;

/// Send a push notification via configured channel
#[allow(dead_code)]
pub async fn send_notification(config: &OfflineReminderConfig, title: &str, body: &str) -> Result<()> {
    if config.endpoint.is_empty() {
        return Ok(());
    }

    let client = reqwest::Client::new();

    match config.channel.as_str() {
        "webhook" => {
            let payload = serde_json::json!({
                "title": title,
                "body": body,
            });
            client
                .post(&config.endpoint)
                .json(&payload)
                .send()
                .await?;
        }
        "bark" => {
            let url = format!("{}/{}/{}", config.endpoint.trim_end_matches('/'), title, body);
            client.get(&url).send().await?;
        }
        "dingtalk" => {
            let payload = serde_json::json!({
                "msgtype": "text",
                "text": {
                    "content": format!("{}\n{}", title, body)
                }
            });
            client
                .post(&config.endpoint)
                .json(&payload)
                .send()
                .await?;
        }
        "telegram" => {
            let payload = serde_json::json!({
                "chat_id": config.token,
                "text": format!("{}\n{}", title, body),
            });
            let url = format!(
                "https://api.telegram.org/bot{}/sendMessage",
                config.endpoint
            );
            client.post(&url).json(&payload).send().await?;
        }
        other => {
            tracing::debug!("Unsupported push channel: {}", other);
        }
    }

    Ok(())
}
