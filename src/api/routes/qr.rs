use crate::api::server::AppState;
use crate::services::qrlogin;
use crate::store::accounts::Account;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Json;
use serde::Deserialize;
use std::sync::Arc;

/// POST /api/qr/create - Generate a QR code for login
pub async fn qr_create(
    State(_state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match qrlogin::request_login_code().await {
        Ok(result) => Ok(Json(serde_json::json!({
            "ok": true,
            "data": {
                "code": result.code,
                "url": result.url,
                "image": result.image,
            }
        }))),
        Err(e) => Ok(Json(serde_json::json!({
            "ok": false,
            "error": format!("获取登录码失败: {}", e),
        }))),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrCheckRequest {
    pub code: String,
    #[serde(default)]
    pub relogin_account_id: Option<String>,
}

/// POST /api/qr/check - Poll QR code scan status
pub async fn qr_check(
    State(state): State<Arc<AppState>>,
    Json(req): Json<QrCheckRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let status = match qrlogin::query_status(&req.code).await {
        Ok(s) => s,
        Err(e) => {
            return Ok(Json(serde_json::json!({
                "ok": true,
                "data": { "status": "Error", "error": e.to_string() }
            })));
        }
    };

    match status {
        qrlogin::ScanStatus::Wait => Ok(Json(serde_json::json!({
            "ok": true,
            "data": { "status": "Wait" }
        }))),

        qrlogin::ScanStatus::Used => Ok(Json(serde_json::json!({
            "ok": true,
            "data": { "status": "Used" }
        }))),

        qrlogin::ScanStatus::Error(msg) => Ok(Json(serde_json::json!({
            "ok": true,
            "data": { "status": "Error", "error": msg }
        }))),

        qrlogin::ScanStatus::Ok {
            ticket,
            uin,
            nickname,
        } => {
            // Exchange ticket for auth code
            let auth_code = match qrlogin::get_auth_code(&ticket).await {
                Ok(code) => code,
                Err(e) => {
                    return Ok(Json(serde_json::json!({
                        "ok": true,
                        "data": { "status": "Error", "error": format!("获取授权码失败: {}", e) }
                    })));
                }
            };

            let avatar = format!("https://q1.qlogo.cn/g?b=qq&nk={}&s=640", uin);

            let account_id;
            if let Some(ref relogin_id) = req.relogin_account_id {
                // Re-login: stop old bot, update code, restart
                account_id = relogin_id.clone();
                let _ = state.engine.stop_bot(&account_id).await;
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                let mut accounts = state.accounts.write().await;
                if let Some(acc) = accounts.data.accounts.iter_mut().find(|a| a.id == account_id) {
                    acc.code = auth_code.clone();
                    acc.remarks = format!("QQ:{}", uin);
                }
                let _ = accounts.save();
                drop(accounts);
                let _ = state.engine.start_bot(&account_id).await;
            } else {
                // New account
                account_id = uuid::Uuid::new_v4().to_string();
                let account = Account {
                    id: account_id.clone(),
                    name: nickname.clone(),
                    code: auth_code.clone(),
                    platform: "qq".to_string(),
                    gid: 0,
                    enabled: true,
                    created_at: chrono::Utc::now().to_rfc3339(),
                    remarks: format!("QQ:{}", uin),
                };
                let mut accounts = state.accounts.write().await;
                let _ = accounts.add_or_update(account);
                drop(accounts);
                let _ = state.engine.start_bot(&account_id).await;
            }

            Ok(Json(serde_json::json!({
                "ok": true,
                "data": {
                    "status": "OK",
                    "code": auth_code,
                    "uin": uin,
                    "avatar": avatar,
                    "nickname": nickname,
                    "accountId": account_id,
                }
            })))
        }
    }
}
