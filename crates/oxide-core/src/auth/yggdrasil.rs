use crate::models::{Account, AccountKind};
use anyhow::{Context, Result, anyhow};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::fs;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YggdrasilPreset {
    ElyBy,
    LittleSkin,
    Custom,
}

impl YggdrasilPreset {
    pub fn default_url(&self) -> &'static str {
        match self {
            Self::ElyBy => "https://authserver.ely.by/api/authlib-injector",
            Self::LittleSkin => "https://littleskin.cn/api/yggdrasil",
            Self::Custom => "",
        }
    }
}

#[derive(Serialize)]
struct AuthAgent<'a> {
    name: &'a str,
    version: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthenticateRequest<'a> {
    agent: AuthAgent<'a>,
    username: &'a str,
    password: &'a str,
    client_token: &'a str,
    request_user: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RefreshRequest<'a> {
    access_token: &'a str,
    client_token: &'a str,
    request_user: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct YggdrasilProfile {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthenticateResponse {
    access_token: String,
    client_token: Option<String>,
    selected_profile: Option<YggdrasilProfile>,
    #[serde(default)]
    available_profiles: Vec<YggdrasilProfile>,
}

#[derive(Deserialize)]
struct YggdrasilError {
    error: Option<String>,
    #[serde(rename = "errorMessage")]
    error_message: Option<String>,
}

#[derive(Deserialize)]
struct AuthlibInjectorLatest {
    download_url: String,
}

/// Normalizes a Yggdrasil API root URL and follows `X-Authlib-Injector-API-Location` if returned.
async fn resolve_api_root(client: &Client, raw_url: &str) -> Result<String> {
    let mut url = raw_url.trim().trim_end_matches('/').to_string();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        url = format!("https://{}", url);
    }

    if let Ok(resp) = client.get(&url).send().await
        && let Some(loc) = resp.headers().get("x-authlib-injector-api-location")
        && let Ok(loc_str) = loc.to_str()
    {
        let resolved = if loc_str.starts_with("http://") || loc_str.starts_with("https://") {
            loc_str.trim_end_matches('/').to_string()
        } else {
            let parsed = reqwest::Url::parse(&url)?;
            parsed
                .join(loc_str)?
                .as_str()
                .trim_end_matches('/')
                .to_string()
        };
        return Ok(resolved);
    }

    Ok(url)
}

fn format_uuid_hyphenated(raw: &str) -> String {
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

pub async fn authenticate_yggdrasil(
    client: &Client,
    api_url: &str,
    username: &str,
    password: &str,
) -> Result<Account> {
    let root = resolve_api_root(client, api_url).await?;
    let client_token = Uuid::new_v4().simple().to_string();
    let endpoint = format!("{}/authserver/authenticate", root);

    let req = AuthenticateRequest {
        agent: AuthAgent {
            name: "Minecraft",
            version: 1,
        },
        username: username.trim(),
        password,
        client_token: &client_token,
        request_user: false,
    };

    let resp = client
        .post(&endpoint)
        .json(&req)
        .send()
        .await
        .with_context(|| format!("Failed to reach {}", endpoint))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if let Ok(err) = serde_json::from_str::<YggdrasilError>(&text) {
            let msg = err
                .error_message
                .or(err.error)
                .unwrap_or_else(|| format!("HTTP {}", status));
            return Err(anyhow!("Yggdrasil auth failed: {}", msg));
        }
        return Err(anyhow!("Yggdrasil auth failed ({}): {}", status, text));
    }

    let data: AuthenticateResponse = resp.json().await.context("Invalid Yggdrasil response")?;
    let profile = data
        .selected_profile
        .or_else(|| data.available_profiles.into_iter().next())
        .ok_or_else(|| anyhow!("No Minecraft profile found on this account"))?;

    Ok(Account {
        id: Uuid::new_v4().to_string(),
        username: profile.name,
        uuid: format_uuid_hyphenated(&profile.id),
        kind: AccountKind::Yggdrasil {
            api_url: root,
            client_token: data.client_token.unwrap_or(client_token),
            access_token: data.access_token,
        },
        custom_cape_path: None,
    })
}

pub async fn refresh_yggdrasil(client: &Client, account: &Account) -> Result<Account> {
    let AccountKind::Yggdrasil {
        api_url,
        client_token,
        access_token,
    } = &account.kind
    else {
        return Err(anyhow!("Account is not a Yggdrasil account"));
    };

    let endpoint = format!("{}/authserver/refresh", api_url.trim_end_matches('/'));
    let req = RefreshRequest {
        access_token,
        client_token,
        request_user: false,
    };

    let resp = client.post(&endpoint).json(&req).send().await?;
    if !resp.status().is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Token refresh failed: {}", text));
    }

    let data: AuthenticateResponse = resp.json().await?;
    let profile = data.selected_profile;
    let mut updated = account.clone();
    if let Some(p) = profile {
        updated.username = p.name;
        updated.uuid = format_uuid_hyphenated(&p.id);
    }
    updated.kind = AccountKind::Yggdrasil {
        api_url: api_url.clone(),
        client_token: data.client_token.unwrap_or_else(|| client_token.clone()),
        access_token: data.access_token,
    };

    Ok(updated)
}

/// Ensures `authlib-injector.jar` exists in `tools_dir`, downloading the latest release if needed.
pub async fn ensure_authlib_injector(client: &Client, tools_dir: &Path) -> Result<PathBuf> {
    let jar_path = tools_dir.join("authlib-injector.jar");
    if jar_path.is_file()
        && let Ok(meta) = fs::metadata(&jar_path).await
        && meta.len() > 1024
    {
        return Ok(jar_path);
    }

    fs::create_dir_all(tools_dir).await?;
    let meta: AuthlibInjectorLatest = client
        .get("https://authlib-injector.yushi.moe/artifact/latest.json")
        .send()
        .await
        .context("Failed to fetch authlib-injector metadata")?
        .json()
        .await?;

    let bytes = client
        .get(&meta.download_url)
        .send()
        .await
        .context("Failed to download authlib-injector.jar")?
        .bytes()
        .await?;

    fs::write(&jar_path, &bytes).await?;
    Ok(jar_path)
}

/// Fetches the Yggdrasil root metadata JSON and returns it Base64-encoded for
/// `-Dauthlibinjector.yggdrasil.prefetched=<base64>` so `authlib-injector` does
/// not block or fail TLS/DNS inside JVM `premain`.
pub async fn prefetch_yggdrasil_metadata(client: &Client, api_url: &str) -> Option<String> {
    let url = api_url.trim();
    if url.is_empty() {
        return None;
    }
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    if bytes.is_empty() {
        return None;
    }
    Some(B64.encode(&bytes))
}
