use crate::runtime::engine::RuntimeEngine;
use crate::worker::bot::BotEvent;

use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;

pub async fn handle_ws(socket: WebSocket, engine: Arc<RuntimeEngine>) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let mut event_rx = engine.panel_tx.subscribe();

    // Send initial ready message
    let ready = serde_json::json!({
        "type": "ready",
        "ok": true,
        "ts": chrono::Utc::now().timestamp_millis(),
    });
    let _ = ws_tx
        .send(Message::Text(serde_json::to_string(&ready).unwrap().into()))
        .await;

    // Send current statuses snapshot
    let statuses = engine.statuses.read().await;
    for (_, status) in statuses.iter() {
        let msg = serde_json::json!({
            "type": "status:update",
            "data": status,
        });
        let _ = ws_tx
            .send(Message::Text(serde_json::to_string(&msg).unwrap().into()))
            .await;
    }
    drop(statuses);

    // Send recent logs snapshot
    let logs = engine.logs.read().await;
    let recent_logs: Vec<_> = logs.iter().rev().take(100).rev().cloned().collect();
    drop(logs);
    if !recent_logs.is_empty() {
        let msg = serde_json::json!({
            "type": "logs:snapshot",
            "data": recent_logs,
        });
        let _ = ws_tx
            .send(Message::Text(serde_json::to_string(&msg).unwrap().into()))
            .await;
    }

    loop {
        tokio::select! {
            // Forward bot events to WebSocket client
            event = event_rx.recv() => {
                match event {
                    Ok(BotEvent::StatusUpdate(status)) => {
                        let msg = serde_json::json!({
                            "type": "status:update",
                            "data": status,
                        });
                        if ws_tx.send(Message::Text(serde_json::to_string(&msg).unwrap().into())).await.is_err() {
                            break;
                        }
                    }
                    Ok(BotEvent::Log(entry)) => {
                        let msg = serde_json::json!({
                            "type": "log:new",
                            "data": entry,
                        });
                        if ws_tx.send(Message::Text(serde_json::to_string(&msg).unwrap().into())).await.is_err() {
                            break;
                        }
                    }
                    Ok(BotEvent::Stopped(account_id)) => {
                        let msg = serde_json::json!({
                            "type": "account-log:new",
                            "data": {
                                "type": "stopped",
                                "accountId": account_id,
                            },
                        });
                        let _ = ws_tx.send(Message::Text(serde_json::to_string(&msg).unwrap().into())).await;
                    }
                    Err(_) => break,
                }
            }

            // Handle incoming messages from client
            msg = ws_rx.next() => {
                match msg {
                    Some(Ok(Message::Text(_))) => {
                        // Client messages (subscribe, etc.) - currently not needed
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
        }
    }
}
