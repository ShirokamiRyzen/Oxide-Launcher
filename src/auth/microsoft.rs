use crate::models::{Account, AccountKind};
use anyhow::{Context, Result, anyhow};
use reqwest::Client;
use serde_json::{Value, json};
use std::time::Duration;
use uuid::Uuid;

const DEFAULT_MS_CLIENT_ID: &str = "c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb";
const MS_SCOPE: &str = "XboxLive.signin offline_access";

#[derive(Debug, Clone)]
pub struct DeviceCodeInfo {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

fn client_id() -> String {
    std::env::var("OXIDE_MS_CLIENT_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_MS_CLIENT_ID.to_string())
}

/// Starts the Microsoft OAuth2 Device Code flow and returns the user code & verification URL.
pub async fn request_device_code(client: &Client) -> Result<DeviceCodeInfo> {
    let cid = client_id();
    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
        .form(&[("client_id", cid.as_str()), ("scope", MS_SCOPE)])
        .send()
        .await
        .context("Failed to contact Microsoft OAuth server")?;

    let status = resp.status();
    let body: Value = resp.json().await.context("Invalid Microsoft response")?;
    if !status.is_success() {
        let msg = body
            .get("error_description")
            .and_then(|v| v.as_str())
            .unwrap_or("Microsoft device code request failed");
        return Err(anyhow!("{}", msg));
    }

    Ok(DeviceCodeInfo {
        device_code: body["device_code"]
            .as_str()
            .ok_or_else(|| anyhow!("Missing device_code"))?
            .to_string(),
        user_code: body["user_code"]
            .as_str()
            .ok_or_else(|| anyhow!("Missing user_code"))?
            .to_string(),
        verification_uri: body["verification_uri"]
            .as_str()
            .unwrap_or("https://www.microsoft.com/link")
            .to_string(),
        expires_in: body["expires_in"].as_u64().unwrap_or(900),
        interval: body["interval"].as_u64().unwrap_or(5).max(1),
    })
}

/// Polls Microsoft OAuth token endpoint until the user completes login, then exchanges for a Minecraft profile.
pub async fn poll_microsoft_login(client: &Client, info: &DeviceCodeInfo) -> Result<Account> {
    let cid = client_id();
    let mut interval_secs = info.interval;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(info.expires_in.min(900));

    let (ms_access, ms_refresh) = loop {
        if tokio::time::Instant::now() >= deadline {
            return Err(anyhow!("Microsoft sign-in timed out. Please try again."));
        }
        tokio::time::sleep(Duration::from_secs(interval_secs)).await;

        let resp = client
            .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", cid.as_str()),
                ("device_code", info.device_code.as_str()),
            ])
            .send()
            .await
            .context("Failed to poll Microsoft token")?;

        let body: Value = resp.json().await.context("Invalid token response")?;
        if let Some(access) = body.get("access_token").and_then(|v| v.as_str()) {
            let refresh = body
                .get("refresh_token")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            break (access.to_string(), refresh);
        }

        match body.get("error").and_then(|v| v.as_str()) {
            Some("authorization_pending") => continue,
            Some("slow_down") => {
                interval_secs += 5;
                continue;
            }
            Some("expired_token") => {
                return Err(anyhow!("Microsoft sign-in code expired. Please try again."));
            }
            Some("access_denied") => {
                return Err(anyhow!("Microsoft sign-in was cancelled."));
            }
            _ => {
                let desc = body
                    .get("error_description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Microsoft authentication failed");
                return Err(anyhow!("{}", desc));
            }
        }
    };

    exchange_ms_token_for_account(client, &ms_access, &ms_refresh, None).await
}

/// Refreshes an existing Microsoft Official account using its stored `refresh_token`.
pub async fn refresh_microsoft(client: &Client, account: &Account) -> Result<Account> {
    let AccountKind::Official { refresh_token, .. } = &account.kind else {
        return Err(anyhow!("Not a Microsoft account"));
    };
    if refresh_token.is_empty() {
        return Err(anyhow!(
            "No refresh token stored; please sign in with Microsoft again."
        ));
    }

    let cid = client_id();
    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", cid.as_str()),
            ("refresh_token", refresh_token.as_str()),
            ("scope", MS_SCOPE),
        ])
        .send()
        .await
        .context("Failed to refresh Microsoft token")?;

    let status = resp.status();
    let body: Value = resp.json().await.context("Invalid refresh response")?;
    if !status.is_success() {
        let msg = body
            .get("error_description")
            .and_then(|v| v.as_str())
            .unwrap_or("Microsoft token refresh failed; please sign in again.");
        return Err(anyhow!("{}", msg));
    }

    let ms_access = body["access_token"]
        .as_str()
        .ok_or_else(|| anyhow!("Missing access_token in refresh response"))?;
    let new_refresh = body
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .unwrap_or(refresh_token);

    exchange_ms_token_for_account(client, ms_access, new_refresh, Some(account)).await
}

async fn exchange_ms_token_for_account(
    client: &Client,
    ms_access: &str,
    ms_refresh: &str,
    existing: Option<&Account>,
) -> Result<Account> {
    // 1. Xbox Live authentication
    let xbl_resp = client
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .header("Accept", "application/json")
        .json(&json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={}", ms_access)
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .context("Xbox Live authentication failed")?;

    let xbl_status = xbl_resp.status();
    let xbl_json: Value = xbl_resp.json().await?;
    if !xbl_status.is_success() {
        return Err(anyhow!("Xbox Live auth error ({})", xbl_status));
    }
    let xbl_token = xbl_json["Token"]
        .as_str()
        .ok_or_else(|| anyhow!("Missing Xbox Live token"))?;
    let uhs = xbl_json
        .pointer("/DisplayClaims/xui/0/uhs")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("Missing Xbox Live uhs"))?;

    // 2. XSTS token
    let xsts_resp = client
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .header("Accept", "application/json")
        .json(&json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbl_token]
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .context("XSTS authorization failed")?;

    let xsts_status = xsts_resp.status();
    let xsts_json: Value = xsts_resp.json().await?;
    if !xsts_status.is_success() {
        let xerr = xsts_json.get("XErr").and_then(|v| v.as_u64()).unwrap_or(0);
        let msg = match xerr {
            2148916233 => "This Microsoft account does not have an Xbox profile. Sign in at xbox.com once to create one.",
            2148916235 => "Xbox Live is not available in your country/region.",
            2148916238 => "Child/under-18 account must be added to a Microsoft Family by an adult.",
            _ => "XSTS authorization failed.",
        };
        return Err(anyhow!("{} (XErr {})", msg, xerr));
    }
    let xsts_token = xsts_json["Token"]
        .as_str()
        .ok_or_else(|| anyhow!("Missing XSTS token"))?;

    // 3. Minecraft Services login
    let mc_resp = client
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&json!({
            "identityToken": format!("XBL3.0 x={};{}", uhs, xsts_token)
        }))
        .send()
        .await
        .context("Minecraft Services login failed")?;

    let mc_status = mc_resp.status();
    let mc_json: Value = mc_resp.json().await?;
    if !mc_status.is_success() {
        return Err(anyhow!("Minecraft Services login error ({})", mc_status));
    }
    let mc_access_token = mc_json["access_token"]
        .as_str()
        .ok_or_else(|| anyhow!("Missing Minecraft access token"))?
        .to_string();

    // 4. Fetch Minecraft profile (verifies game ownership)
    let prof_resp = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc_access_token)
        .send()
        .await
        .context("Failed to fetch Minecraft profile")?;

    if !prof_resp.status().is_success() {
        return Err(anyhow!(
            "This Microsoft account does not own Minecraft: Java Edition."
        ));
    }
    let prof: Value = prof_resp.json().await?;
    let raw_uuid = prof["id"]
        .as_str()
        .ok_or_else(|| anyhow!("Missing profile UUID"))?;
    let username = prof["name"]
        .as_str()
        .ok_or_else(|| anyhow!("Missing profile username"))?
        .to_string();

    let uuid = format_dashed_uuid(raw_uuid);

    Ok(Account {
        id: existing
            .map(|a| a.id.clone())
            .unwrap_or_else(|| Uuid::new_v4().to_string()),
        username,
        uuid,
        kind: AccountKind::Official {
            access_token: mc_access_token,
            refresh_token: ms_refresh.to_string(),
        },
        custom_cape_path: existing.and_then(|a| a.custom_cape_path.clone()),
    })
}

fn format_dashed_uuid(raw: &str) -> String {
    let clean = raw.replace('-', "");
    if clean.len() == 32 {
        format!(
            "{}-{}-{}-{}-{}",
            &clean[0..8],
            &clean[8..12],
            &clean[12..16],
            &clean[16..20],
            &clean[20..32]
        )
    } else {
        raw.to_string()
    }
}
