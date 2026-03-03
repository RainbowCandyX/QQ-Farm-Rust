use anyhow::{anyhow, Result};
use serde::Deserialize;

const QUA: &str = "V1_HT5_QDT_0.70.2209190_x64_0_DEV_D";
const APPID: &str = "1112386029";
const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

fn default_headers() -> reqwest::header::HeaderMap {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert("qua", QUA.parse().unwrap());
    headers.insert("accept", "application/json".parse().unwrap());
    headers.insert("content-type", "application/json".parse().unwrap());
    headers.insert("user-agent", CHROME_UA.parse().unwrap());
    headers
}

/// QR login result
pub struct QrLoginCode {
    /// Login code for polling
    pub code: String,
    /// URL to encode as QR image
    pub url: String,
    /// Base64-encoded PNG QR code image
    pub image: String,
}

/// Scan status
pub enum ScanStatus {
    /// Waiting for scan
    Wait,
    /// Scanned and authorized
    Ok {
        ticket: String,
        uin: String,
        nickname: String,
    },
    /// QR code expired
    Used,
    /// Error
    Error(String),
}

/// Step 1: Request a login code from QQ mini-program auth
pub async fn request_login_code() -> Result<QrLoginCode> {
    let client = reqwest::Client::new();

    let resp = client
        .get("https://q.qq.com/ide/devtoolAuth/GetLoginCode")
        .headers(default_headers())
        .send()
        .await?;

    #[derive(Deserialize)]
    struct LoginCodeData {
        code: String,
    }
    #[derive(Deserialize)]
    struct LoginCodeResp {
        code: i64,
        data: Option<LoginCodeData>,
    }

    let body: LoginCodeResp = resp.json().await?;
    if body.code != 0 {
        return Err(anyhow!("GetLoginCode failed with code: {}", body.code));
    }

    let login_code = body
        .data
        .ok_or_else(|| anyhow!("GetLoginCode returned no data"))?
        .code;

    let login_url = format!(
        "https://h5.qzone.qq.com/qqq/code/{}?_proxy=1&from=ide",
        login_code
    );

    // Generate QR code as base64 PNG
    let qr = qrcode::QrCode::with_error_correction_level(login_url.as_bytes(), qrcode::EcLevel::M)
        .map_err(|e| anyhow!("QR code generation failed: {}", e))?;

    // Render as SVG for the web UI (lighter than PNG)
    let svg = qr_to_svg(&qr);
    let image_data = format!("data:image/svg+xml;base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, svg.as_bytes()));

    Ok(QrLoginCode {
        code: login_code,
        url: login_url,
        image: image_data,
    })
}

/// Step 2: Poll scan status
pub async fn query_status(code: &str) -> Result<ScanStatus> {
    let client = reqwest::Client::new();

    let url = format!(
        "https://q.qq.com/ide/devtoolAuth/syncScanSateGetTicket?code={}",
        code
    );

    let resp = client
        .get(&url)
        .headers(default_headers())
        .send()
        .await?;

    #[derive(Deserialize)]
    struct StatusData {
        #[serde(default)]
        ok: i64,
        #[serde(default)]
        ticket: String,
        #[serde(default)]
        uin: String,
        #[serde(default)]
        nick: String,
    }
    #[derive(Deserialize)]
    struct StatusResp {
        code: i64,
        #[serde(default)]
        data: Option<StatusData>,
    }

    let body: StatusResp = resp.json().await?;

    if body.code == -10003 {
        return Ok(ScanStatus::Used);
    }

    if body.code != 0 {
        return Ok(ScanStatus::Error(format!("code: {}", body.code)));
    }

    match body.data {
        Some(data) if data.ok == 1 => Ok(ScanStatus::Ok {
            ticket: data.ticket,
            uin: data.uin,
            nickname: data.nick,
        }),
        _ => Ok(ScanStatus::Wait),
    }
}

/// Step 3: Exchange ticket for auth code
pub async fn get_auth_code(ticket: &str) -> Result<String> {
    let client = reqwest::Client::new();

    let body = serde_json::json!({
        "appid": APPID,
        "ticket": ticket,
    });

    let resp = client
        .post("https://q.qq.com/ide/login")
        .headers(default_headers())
        .json(&body)
        .send()
        .await?;

    #[derive(Deserialize)]
    struct AuthResp {
        #[serde(default)]
        code: String,
    }

    let auth: AuthResp = resp.json().await?;
    if auth.code.is_empty() {
        return Err(anyhow!("Failed to get auth code"));
    }

    Ok(auth.code)
}

/// Generate a simple SVG QR code
fn qr_to_svg(qr: &qrcode::QrCode) -> String {
    let modules = qr.width();
    let margin = 2;
    let scale = 8;
    let size = (modules + margin * 2) * scale;

    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" width="{size}" height="{size}"><rect width="{size}" height="{size}" fill="white"/>"#,
    );

    for y in 0..modules {
        for x in 0..modules {
            if qr[(x, y)] == qrcode::Color::Dark {
                let px = (x + margin) * scale;
                let py = (y + margin) * scale;
                svg.push_str(&format!(
                    r#"<rect x="{px}" y="{py}" width="{scale}" height="{scale}" fill="black"/>"#,
                ));
            }
        }
    }

    svg.push_str("</svg>");
    svg
}
