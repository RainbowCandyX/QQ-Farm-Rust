use crate::config::constants::*;
use crate::net::codec::Codec;
use crate::net::events::{GameEvent, ItemChange};
use crate::proto::{corepb, friendpb, gatepb, plantpb, taskpb, userpb};
use crate::util::time;

use anyhow::{anyhow, Result};
use futures_util::{SinkExt, StreamExt};
use prost::Message;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::net::TcpStream;
use tokio::sync::{broadcast, mpsc, oneshot, RwLock};
use tokio::time::{timeout, Duration};
use tokio_tungstenite::tungstenite::http::Uri;
use tokio_tungstenite::{connect_async_with_config, tungstenite, MaybeTlsStream, WebSocketStream};

type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// User state maintained by the connection
#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct UserState {
    pub gid: i64,
    pub name: String,
    pub level: i64,
    pub gold: i64,
    pub exp: i64,
    pub coupon: i64,
    pub platform: String,
}

pub type SharedUserState = Arc<RwLock<UserState>>;

/// Commands to send to the connection task
enum ConnCmd {
    /// Send an RPC request
    Request {
        service: String,
        method: String,
        body: Vec<u8>,
        tx: oneshot::Sender<Result<Vec<u8>>>,
    },
    /// Shutdown the connection
    Shutdown,
}

/// Game server connection handle
#[derive(Clone)]
pub struct GameConnection {
    cmd_tx: mpsc::Sender<ConnCmd>,
    pub user_state: SharedUserState,
    pub event_rx: broadcast::Sender<GameEvent>,
}

impl GameConnection {
    /// Send an RPC request and wait for response
    pub async fn call(&self, service: &str, method: &str, body: Vec<u8>) -> Result<Vec<u8>> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(ConnCmd::Request {
                service: service.to_string(),
                method: method.to_string(),
                body,
                tx,
            })
            .await
            .map_err(|_| anyhow!("Connection closed"))?;

        match timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS), rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(anyhow!("Response channel closed")),
            Err(_) => Err(anyhow!("Request timeout after {}s", REQUEST_TIMEOUT_SECS)),
        }
    }

    /// Send typed RPC request (encode + call + decode)
    pub async fn rpc<Req: Message, Resp: Message + Default>(
        &self,
        service: &str,
        method: &str,
        req: &Req,
    ) -> Result<Resp> {
        let body = req.encode_to_vec();
        let resp_bytes = self.call(service, method, body).await?;
        Resp::decode(resp_bytes.as_slice())
            .map_err(|e| anyhow!("Failed to decode {}.{} response: {}", service, method, e))
    }

    /// Subscribe to game events
    pub fn subscribe_events(&self) -> broadcast::Receiver<GameEvent> {
        self.event_rx.subscribe()
    }

    /// Shutdown the connection
    pub async fn shutdown(&self) {
        let _ = self.cmd_tx.send(ConnCmd::Shutdown).await;
    }
}

/// Connect to the game server, perform login, and return a GameConnection handle
pub async fn connect(code: &str, platform: &str) -> Result<GameConnection> {
    let url = format!(
        "{}?platform={}&os={}&ver={}&code={}&openID=",
        SERVER_URL, platform, platform, CLIENT_VERSION, code
    );

    let uri: Uri = url.parse()?;
    let host = uri.host().unwrap_or("gate-obt.nqf.qq.com");

    let request = tungstenite::http::Request::builder()
        .uri(&url)
        .header("Host", host)
        .header("Origin", "https://gate-obt.nqf.qq.com")
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/107.0.0.0 Safari/537.36 MicroMessenger/7.0.20.1781(0x6700143B) NetType/WIFI WindowsWechat(0x63090a13) XWEB/8555",
        )
        .header("Sec-WebSocket-Version", "13")
        .header("Sec-WebSocket-Key", tungstenite::handshake::client::generate_key())
        .header("Connection", "Upgrade")
        .header("Upgrade", "websocket")
        .body(())?;

    let (ws_stream, _) = connect_async_with_config(request, None, false).await?;

    let codec = Arc::new(Codec::new());
    let user_state: SharedUserState = Arc::new(RwLock::new(UserState {
        platform: platform.to_string(),
        ..Default::default()
    }));
    let (event_tx, _) = broadcast::channel::<GameEvent>(256);
    let (cmd_tx, cmd_rx) = mpsc::channel::<ConnCmd>(64);

    // Perform login
    let login_reply = do_login(&codec, &ws_stream, &user_state).await;

    let conn = GameConnection {
        cmd_tx,
        user_state: user_state.clone(),
        event_rx: event_tx.clone(),
    };

    // Spawn the connection task
    let codec_clone = codec.clone();
    let user_state_clone = user_state.clone();
    let event_tx_clone = event_tx.clone();
    tokio::spawn(async move {
        connection_loop(
            ws_stream,
            codec_clone,
            user_state_clone,
            event_tx_clone,
            cmd_rx,
        )
        .await;
    });

    // If login failed, return error after spawning (so shutdown works)
    login_reply?;

    // Start heartbeat
    let cmd_tx_hb = conn.cmd_tx.clone();
    let user_state_hb = user_state.clone();
    tokio::spawn(async move {
        heartbeat_loop(cmd_tx_hb, user_state_hb).await;
    });

    Ok(conn)
}

async fn do_login(
    _codec: &Codec,
    _ws: &WsStream,
    _user_state: &SharedUserState,
) -> Result<()> {
    // We need to send login on a raw stream before the main loop starts
    // This is a simplified approach - we'll handle login in the main loop instead
    Ok(())
}

async fn connection_loop(
    ws: WsStream,
    codec: Arc<Codec>,
    user_state: SharedUserState,
    event_tx: broadcast::Sender<GameEvent>,
    mut cmd_rx: mpsc::Receiver<ConnCmd>,
) {
    let (mut ws_tx, mut ws_rx) = ws.split();
    let mut pending: HashMap<i64, oneshot::Sender<Result<Vec<u8>>>> = HashMap::new();
    let mut login_done = false;

    // Send login request first
    let login_req = userpb::LoginRequest {
        sharer_id: 0,
        sharer_open_id: String::new(),
        device_info: Some(userpb::DeviceInfo {
            client_version: CLIENT_VERSION.to_string(),
            sys_software: "iOS 26.2.1".to_string(),
            sys_hardware: String::new(),
            telecom_oper: String::new(),
            network: "wifi".to_string(),
            screen_width: 0,
            screen_height: 0,
            density: 0.0,
            cpu: String::new(),
            memory: 7672,
            gl_render: String::new(),
            gl_version: String::new(),
            device_id: String::new(),
            android_oaid: String::new(),
            ios_caid: String::new(),
        }),
        share_cfg_id: 0,
        scene_id: "1256".to_string(),
        report_data: Some(userpb::ReportData {
            callback: String::new(),
            cd_extend_info: String::new(),
            click_id: String::new(),
            clue_token: String::new(),
            minigame_channel: "other".to_string(),
            minigame_platid: 2,
            req_id: String::new(),
            trackid: String::new(),
        }),
    };

    let (login_seq, login_bytes) =
        codec.encode_request(USER_SERVICE, "Login", login_req.encode_to_vec());

    // Create a channel for login response
    let (login_tx, _login_rx) = oneshot::channel::<Result<Vec<u8>>>();
    pending.insert(login_seq, login_tx);

    if let Err(e) = ws_tx
        .send(tungstenite::Message::Binary(login_bytes.into()))
        .await
    {
        tracing::error!("Failed to send login request: {}", e);
        return;
    }

    loop {
        tokio::select! {
            // Receive messages from WebSocket
            msg = ws_rx.next() => {
                match msg {
                    Some(Ok(tungstenite::Message::Binary(data))) => {
                        match Codec::decode_message(&data) {
                            Ok(gate_msg) => {
                                if let Some(meta) = &gate_msg.meta {
                                    codec.update_server_seq(meta.server_seq);

                                    match meta.message_type {
                                        // Response
                                        2 => {
                                            let seq = meta.client_seq;
                                            if let Some(tx) = pending.remove(&seq) {
                                                if meta.error_code != 0 {
                                                    let _ = tx.send(Err(anyhow!(
                                                        "Error {}: {}",
                                                        meta.error_code,
                                                        meta.error_message
                                                    )));
                                                } else {
                                                    // Handle login response specially
                                                    if !login_done && meta.method_name == "Login" {
                                                        if let Ok(reply) = userpb::LoginReply::decode(gate_msg.body.as_slice()) {
                                                            if let Some(basic) = &reply.basic {
                                                                let mut state = user_state.write().await;
                                                                state.gid = basic.gid;
                                                                state.name = basic.name.clone();
                                                                state.level = basic.level;
                                                                state.gold = basic.gold;
                                                                state.exp = basic.exp;
                                                                drop(state);

                                                                if reply.time_now_millis > 0 {
                                                                    time::sync_server_time(reply.time_now_millis);
                                                                }

                                                                tracing::info!(
                                                                    "登录成功: {} (Lv{}) 金币:{} GID:{}",
                                                                    basic.name, basic.level, basic.gold, basic.gid
                                                                );
                                                            }
                                                            login_done = true;
                                                        }
                                                    }
                                                    let _ = tx.send(Ok(gate_msg.body));
                                                }
                                            }
                                        }
                                        // Notify
                                        3 => {
                                            handle_notify(&gate_msg.body, &user_state, &event_tx).await;
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            Err(e) => {
                                tracing::warn!("Failed to decode message: {}", e);
                            }
                        }
                    }
                    Some(Ok(tungstenite::Message::Close(_))) | None => {
                        tracing::warn!("WebSocket connection closed");
                        let _ = event_tx.send(GameEvent::Disconnected);
                        break;
                    }
                    Some(Err(e)) => {
                        tracing::error!("WebSocket error: {}", e);
                        let _ = event_tx.send(GameEvent::WsError {
                            code: 0,
                            message: e.to_string(),
                        });
                        break;
                    }
                    _ => {} // Ping/Pong/Text - ignore
                }
            }

            // Process commands from the GameConnection handle
            cmd = cmd_rx.recv() => {
                match cmd {
                    Some(ConnCmd::Request { service, method, body, tx }) => {
                        let (seq, encoded) = codec.encode_request(&service, &method, body);
                        pending.insert(seq, tx);
                        if let Err(e) = ws_tx.send(tungstenite::Message::Binary(encoded.into())).await {
                            tracing::error!("Failed to send request: {}", e);
                            if let Some(tx) = pending.remove(&seq) {
                                let _ = tx.send(Err(anyhow!("Send failed: {}", e)));
                            }
                        }
                    }
                    Some(ConnCmd::Shutdown) | None => {
                        tracing::info!("Connection shutting down");
                        let _ = ws_tx.close().await;
                        break;
                    }
                }
            }
        }
    }

    // Drain remaining pending requests
    for (_, tx) in pending.drain() {
        let _ = tx.send(Err(anyhow!("Connection closed")));
    }
}

async fn handle_notify(
    body: &[u8],
    user_state: &SharedUserState,
    event_tx: &broadcast::Sender<GameEvent>,
) {
    // Decode as EventMessage
    let Ok(event_msg) = gatepb::EventMessage::decode(body) else {
        return;
    };

    let msg_type = &event_msg.message_type;
    let body = &event_msg.body;

    match msg_type.as_str() {
        "KickoutNotify" => {
            if let Ok(notify) = gatepb::KickoutNotify::decode(body.as_slice()) {
                tracing::warn!("被踢下线: {} ({})", notify.reason_message, notify.reason);
                let _ = event_tx.send(GameEvent::Kickout {
                    reason: notify.reason,
                    message: notify.reason_message,
                });
            }
        }
        "LandsNotify" => {
            if let Ok(notify) = plantpb::LandsNotify::decode(body.as_slice()) {
                let _ = event_tx.send(GameEvent::LandsChanged {
                    lands: notify.lands,
                    host_gid: notify.host_gid,
                });
            }
        }
        "ItemNotify" => {
            // ItemNotify is in the itempb namespace (from notifypb.proto)
            // We decode it manually since it shares the itempb package
            if let Ok(notify) = decode_item_notify(body) {
                let mut changes = Vec::new();
                let mut state = user_state.write().await;
                for chg in &notify {
                    match chg.id {
                        1101 => {
                            state.exp = chg.count;
                        }
                        1 | 1001 => {
                            state.gold = chg.count;
                        }
                        1002 => {
                            state.coupon = chg.count;
                        }
                        _ => {}
                    }
                    changes.push(chg.clone());
                }
                drop(state);
                let _ = event_tx.send(GameEvent::ItemNotify { changes });
            }
        }
        "BasicNotify" => {
            if let Ok(notify) = userpb::BasicNotify::decode(body.as_slice()) {
                if let Some(basic) = notify.basic {
                    let mut state = user_state.write().await;
                    if basic.level > state.level {
                        tracing::info!("升级! Lv{} -> Lv{}", state.level, basic.level);
                    }
                    state.level = basic.level;
                    state.gold = basic.gold;
                    state.exp = basic.exp;
                    state.name = basic.name.clone();
                    drop(state);
                    let _ = event_tx.send(GameEvent::BasicNotify { basic });
                }
            }
        }
        "FriendApplicationReceivedNotify" => {
            if let Ok(notify) =
                friendpb::FriendApplicationReceivedNotify::decode(body.as_slice())
            {
                tracing::info!("收到{}个好友申请", notify.applications.len());
                let _ = event_tx.send(GameEvent::FriendApplicationReceived {
                    applications: notify.applications,
                });
            }
        }
        "FriendAddedNotify" => {
            if let Ok(notify) = friendpb::FriendAddedNotify::decode(body.as_slice()) {
                for f in &notify.friends {
                    tracing::info!("新好友: {}", f.name);
                }
                let _ = event_tx.send(GameEvent::FriendAdded {
                    friends: notify.friends,
                });
            }
        }
        "TaskInfoNotify" => {
            if let Ok(notify) = taskpb::TaskInfoNotify::decode(body.as_slice()) {
                if let Some(task_info) = notify.task_info {
                    let _ = event_tx.send(GameEvent::TaskInfoNotify { task_info });
                }
            }
        }
        other => {
            tracing::debug!("Unhandled notification: {}", other);
        }
    }
}

fn decode_item_notify(body: &[u8]) -> Result<Vec<ItemChange>> {
    // ItemNotify { repeated ItemChg items = 1; }
    // We need to handle this carefully since it shares package with itempb
    // Use a simple manual decode approach
    #[derive(prost::Message)]
    struct ItemNotifyMsg {
        #[prost(message, repeated, tag = "1")]
        items: Vec<corepb::ItemChg>,
    }

    let notify = ItemNotifyMsg::decode(body)?;
    let mut changes = Vec::new();
    for chg in notify.items {
        if let Some(item) = chg.item {
            changes.push(ItemChange {
                id: item.id,
                count: item.count,
                delta: chg.delta,
            });
        }
    }
    Ok(changes)
}

async fn heartbeat_loop(cmd_tx: mpsc::Sender<ConnCmd>, user_state: SharedUserState) {
    let mut interval = tokio::time::interval(Duration::from_secs(HEARTBEAT_INTERVAL_SECS));
    loop {
        interval.tick().await;
        let state = user_state.read().await;
        let gid = state.gid;
        drop(state);

        if gid == 0 {
            continue; // Not logged in yet
        }

        let req = userpb::HeartbeatRequest {
            gid,
            client_version: CLIENT_VERSION.to_string(),
        };

        let (tx, rx) = oneshot::channel();
        if cmd_tx
            .send(ConnCmd::Request {
                service: USER_SERVICE.to_string(),
                method: "Heartbeat".to_string(),
                body: req.encode_to_vec(),
                tx,
            })
            .await
            .is_err()
        {
            break; // Connection closed
        }

        match timeout(Duration::from_secs(10), rx).await {
            Ok(Ok(Ok(resp_bytes))) => {
                if let Ok(reply) = userpb::HeartbeatReply::decode(resp_bytes.as_slice()) {
                    if reply.server_time > 0 {
                        time::sync_server_time(reply.server_time * 1000);
                    }
                }
            }
            Ok(Ok(Err(e))) => {
                tracing::warn!("Heartbeat error: {}", e);
            }
            _ => {
                tracing::warn!("Heartbeat timeout");
            }
        }
    }
}
