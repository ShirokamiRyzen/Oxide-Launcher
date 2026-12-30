use crate::models::{Account, AccountKind};
use anyhow::{Context, Result, anyhow};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use image::imageops::{FilterType, overlay};
use image::{ImageFormat, RgbaImage};
use reqwest::Client;
use serde_json::{Value, json};
use std::io::Cursor;
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Crops the 8x8 Minecraft face + 8x8 hat overlay from a 64x64 (or 64x32) skin PNG and upscales to 64x64.
pub fn render_head_png(skin_bytes: &[u8]) -> Result<Vec<u8>> {
    let img = image::load_from_memory(skin_bytes)
        .context("Invalid skin PNG")?
        .to_rgba8();
    let (w, h) = img.dimensions();
    if w < 64 || h < 32 {
        return Err(anyhow!("Skin dimensions too small ({}x{})", w, h));
    }

    let scale = (w / 64).max(1);
    let mut head: RgbaImage = image::imageops::crop_imm(
        &img,
        8 * scale,
        8 * scale,
        8 * scale,
        8 * scale,
    )
    .to_image();

    let hat: RgbaImage = image::imageops::crop_imm(
        &img,
        40 * scale,
        8 * scale,
        8 * scale,
        8 * scale,
    )
    .to_image();
    overlay(&mut head, &hat, 0, 0);

    let upscaled = image::imageops::resize(&head, 64, 64, FilterType::Nearest);
    let mut out = Vec::new();
    upscaled.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)?;
    Ok(out)
}

/// Crops the front cape face (10x16 region at x=1..11, y=1..17 on a 64x32 cape) and upscales to 40x64.
pub fn render_cape_preview_png(cape_bytes: &[u8]) -> Result<Vec<u8>> {
    let img = image::load_from_memory(cape_bytes)
        .context("Invalid cape PNG")?
        .to_rgba8();
    let (w, h) = img.dimensions();
    if w < 22 || h < 17 {
        return Err(anyhow!("Cape dimensions too small ({}x{})", w, h));
    }

    let scale = (w / 64).max(1);
    let front: RgbaImage = image::imageops::crop_imm(
        &img,
        scale,
        scale,
        10 * scale,
        16 * scale,
    )
    .to_image();

    let upscaled = image::imageops::resize(&front, 40, 64, FilterType::Nearest);
    let mut out = Vec::new();
    upscaled.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)?;
    Ok(out)
}

pub fn skin_cache_path(skins_dir: &Path, account_id: &str) -> std::path::PathBuf {
    skins_dir.join(format!("{}_skin.png", account_id))
}

pub fn skin_model_cache_path(skins_dir: &Path, account_id: &str) -> std::path::PathBuf {
    skins_dir.join(format!("{}_model.txt", account_id))
}

pub fn head_cache_path(skins_dir: &Path, account_id: &str) -> std::path::PathBuf {
    skins_dir.join(format!("{}_head.png", account_id))
}

pub fn cape_cache_path(skins_dir: &Path, account_id: &str) -> std::path::PathBuf {
    skins_dir.join(format!("{}_cape.png", account_id))
}

pub fn cape_raw_cache_path(skins_dir: &Path, account_id: &str) -> std::path::PathBuf {
    skins_dir.join(format!("{}_cape_raw.png", account_id))
}

#[derive(Debug, Default)]
pub struct AccountTextures {
    pub head_png: Option<Vec<u8>>,
    pub cape_png: Option<Vec<u8>>,
    pub skin_raw_png: Option<Vec<u8>>,
    pub cape_raw_png: Option<Vec<u8>>,
    pub is_slim: bool,
}

/// Fetches the account's skin head & cape preview from its Yggdrasil platform (and/or custom cape file).
pub async fn fetch_account_textures(
    client: &Client,
    account: &Account,
    skins_dir: &Path,
) -> Result<AccountTextures> {
    tokio::fs::create_dir_all(skins_dir).await?;

    let mut out = AccountTextures::default();

    if let Some(custom_cape) = &account.custom_cape_path
        && let Ok(bytes) = tokio::fs::read(custom_cape).await
        && let Ok(preview) = render_cape_preview_png(&bytes)
    {
        let _ = tokio::fs::write(cape_raw_cache_path(skins_dir, &account.id), &bytes).await;
        let _ = tokio::fs::write(cape_cache_path(skins_dir, &account.id), &preview).await;
        out.cape_raw_png = Some(bytes);
        out.cape_png = Some(preview);
    }

    let profile_url_opt = match &account.kind {
        AccountKind::Yggdrasil { api_url, .. } => {
            let uuid_clean = account.uuid.replace('-', "");
            Some(format!(
                "{}/sessionserver/session/minecraft/profile/{}",
                api_url.trim_end_matches('/'),
                uuid_clean
            ))
        }
        AccountKind::Official { .. } => {
            let uuid_clean = account.uuid.replace('-', "");
            Some(format!(
                "https://sessionserver.mojang.com/session/minecraft/profile/{}",
                uuid_clean
            ))
        }
        AccountKind::Offline => None,
    };

    if let Some(profile_url) = profile_url_opt {

        if let Ok(resp) = client.get(&profile_url).send().await
            && resp.status().is_success()
            && let Ok(profile) = resp.json::<Value>().await
            && let Some(props) = profile.get("properties").and_then(|p| p.as_array())
            && let Some(tex_prop) = props
                .iter()
                .find(|p| p.get("name").and_then(|n| n.as_str()) == Some("textures"))
            && let Some(val_b64) = tex_prop.get("value").and_then(|v| v.as_str())
            && let Ok(decoded) = B64.decode(val_b64.trim())
            && let Ok(tex_json) = serde_json::from_slice::<Value>(&decoded)
        {
            out.is_slim = tex_json
                .pointer("/textures/SKIN/metadata/model")
                .and_then(|m| m.as_str())
                == Some("slim");
            let _ = tokio::fs::write(
                skin_model_cache_path(skins_dir, &account.id),
                if out.is_slim { "slim" } else { "classic" },
            )
            .await;

            if let Some(skin_url) = tex_json
                .pointer("/textures/SKIN/url")
                .and_then(|u| u.as_str())
                && let Ok(skin_resp) = client.get(skin_url).send().await
                && skin_resp.status().is_success()
                && let Ok(skin_bytes) = skin_resp.bytes().await
            {
                let skin_vec = skin_bytes.to_vec();
                let _ = tokio::fs::write(skin_cache_path(skins_dir, &account.id), &skin_vec).await;
                if let Ok(rendered) = render_head_png(&skin_vec) {
                    let _ = tokio::fs::write(head_cache_path(skins_dir, &account.id), &rendered).await;
                    out.head_png = Some(rendered);
                }
                out.skin_raw_png = Some(skin_vec);
            }

            if out.cape_raw_png.is_none()
                && let Some(cape_url) = tex_json
                    .pointer("/textures/CAPE/url")
                    .and_then(|u| u.as_str())
                && let Ok(cape_resp) = client.get(cape_url).send().await
                && cape_resp.status().is_success()
                && let Ok(cape_bytes) = cape_resp.bytes().await
            {
                let cape_vec = cape_bytes.to_vec();
                let _ = tokio::fs::write(cape_raw_cache_path(skins_dir, &account.id), &cape_vec).await;
                if let Ok(rendered) = render_cape_preview_png(&cape_vec) {
                    let _ = tokio::fs::write(cape_cache_path(skins_dir, &account.id), &rendered).await;
                    out.cape_png = Some(rendered);
                }
                out.cape_raw_png = Some(cape_vec);
            }
        }
    }

    Ok(out)
}

/// Starts a lightweight local Yggdrasil proxy for `authlib-injector` that injects a custom cape URL.
pub async fn start_cape_proxy(
    client: Client,
    account: Account,
    cape_bytes: Vec<u8>,
) -> Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();

    let upstream_root = match &account.kind {
        AccountKind::Yggdrasil { api_url, .. } => Some(api_url.trim_end_matches('/').to_string()),
        _ => None,
    };

    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let client = client.clone();
            let account = account.clone();
            let cape_bytes = cape_bytes.clone();
            let upstream_root = upstream_root.clone();

            tokio::spawn(async move {
                let mut buf = vec![0u8; 16384];
                let Ok(n) = stream.read(&mut buf).await else {
                    return;
                };
                if n == 0 {
                    return;
                }
                let req_str = String::from_utf8_lossy(&buf[..n]);
                let mut lines = req_str.split("\r\n");
                let first_line = lines.next().unwrap_or("");
                let mut parts = first_line.split_whitespace();
                let method = parts.next().unwrap_or("GET");
                let path = parts.next().unwrap_or("/");

                let body_start = req_str.find("\r\n\r\n").map(|i| i + 4).unwrap_or(n);
                let req_body = buf[body_start..n].to_vec();

                if path == "/cape.png" {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        cape_bytes.len()
                    );
                    let _ = stream.write_all(header.as_bytes()).await;
                    let _ = stream.write_all(&cape_bytes).await;
                    return;
                }

                if path == "/" {
                    let mut meta = json!({
                        "meta": { "serverName": "Oxide Offline", "implementationName": "Oxide" },
                        "skinDomains": ["127.0.0.1", "localhost"]
                    });
                    if let Some(root) = &upstream_root
                        && let Ok(resp) = client.get(root).send().await
                        && let Ok(v) = resp.json::<Value>().await
                    {
                        meta = v;
                    }

                    if let Some(domains) = meta.get_mut("skinDomains").and_then(|d| d.as_array_mut()) {
                        if !domains.iter().any(|d| d.as_str() == Some("127.0.0.1")) {
                            domains.push(json!("127.0.0.1"));
                        }
                    } else {
                        meta["skinDomains"] = json!(["127.0.0.1"]);
                    }
                    let json_bytes = serde_json::to_vec(&meta).unwrap_or_default();
                    let _ = write_http_json(&mut stream, 200, &json_bytes).await;
                    return;
                }

                if path.starts_with("/sessionserver/session/minecraft/profile/") {
                    let target_uuid = path
                        .trim_start_matches("/sessionserver/session/minecraft/profile/")
                        .split('?')
                        .next()
                        .unwrap_or("");
                    let mut profile = json!({
                        "id": account.uuid.replace('-', ""),
                        "name": account.username,
                        "properties": []
                    });
                    if let Some(root) = &upstream_root {
                        let url = format!("{}{}", root, path);
                        if let Ok(resp) = client.get(&url).send().await
                            && let Ok(v) = resp.json::<Value>().await
                        {
                            profile = v;
                        }
                    }

                    if target_uuid.eq_ignore_ascii_case(&account.uuid.replace('-', "")) {
                        let mut tex_obj = json!({
                            "timestamp": 0,
                            "profileId": account.uuid.replace('-', ""),
                            "profileName": account.username,
                            "textures": {}
                        });
                        if let Some(props) = profile.get("properties").and_then(|p| p.as_array())
                            && let Some(tp) = props.iter().find(|p| p.get("name").and_then(|n| n.as_str()) == Some("textures"))
                            && let Some(v) = tp.get("value").and_then(|v| v.as_str())
                            && let Ok(dec) = B64.decode(v.trim())
                            && let Ok(parsed) = serde_json::from_slice::<Value>(&dec)
                        {
                            tex_obj = parsed;
                        }
                        tex_obj["textures"]["CAPE"] = json!({
                            "url": format!("http://127.0.0.1:{}/cape.png", port)
                        });
                        let encoded = B64.encode(serde_json::to_vec(&tex_obj).unwrap_or_default());
                        profile["properties"] = json!([{ "name": "textures", "value": encoded }]);
                    }

                    let json_bytes = serde_json::to_vec(&profile).unwrap_or_default();
                    let _ = write_http_json(&mut stream, 200, &json_bytes).await;
                    return;
                }

                // Forward any other auth/session calls to upstream Yggdrasil server
                if let Some(root) = &upstream_root {
                    let url = format!("{}{}", root, path);
                    let req = match method {
                        "POST" => client.post(&url).header("Content-Type", "application/json").body(req_body),
                        _ => client.get(&url),
                    };
                    if let Ok(resp) = req.send().await {
                        let status = resp.status().as_u16();
                        let bytes = resp.bytes().await.unwrap_or_default();
                        let _ = write_http_json(&mut stream, status, &bytes).await;
                        return;
                    }
                }

                let _ = write_http_json(&mut stream, 204, &[]).await;
            });
        }
    });

    Ok(port)
}

async fn write_http_json(
    stream: &mut tokio::net::TcpStream,
    status: u16,
    body: &[u8],
) -> std::io::Result<()> {
    let reason = if status == 200 {
        "OK"
    } else if status == 204 {
        "No Content"
    } else {
        "Error"
    };
    let header = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        reason,
        body.len()
    );
    stream.write_all(header.as_bytes()).await?;
    if !body.is_empty() {
        stream.write_all(body).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn test_render_head_and_cape_preview() {
        let mut skin = RgbaImage::new(64, 64);
        skin.put_pixel(8, 8, Rgba([200, 150, 100, 255]));
        skin.put_pixel(40, 8, Rgba([10, 20, 30, 255]));
        let mut skin_bytes = Vec::new();
        skin.write_to(&mut Cursor::new(&mut skin_bytes), ImageFormat::Png)
            .unwrap();

        let head = render_head_png(&skin_bytes).unwrap();
        let decoded_head = image::load_from_memory(&head).unwrap().to_rgba8();
        assert_eq!(decoded_head.dimensions(), (64, 64));
        assert_eq!(*decoded_head.get_pixel(0, 0), Rgba([10, 20, 30, 255]));

        let mut cape = RgbaImage::new(64, 32);
        cape.put_pixel(1, 1, Rgba([255, 0, 0, 255]));
        let mut cape_bytes = Vec::new();
        cape.write_to(&mut Cursor::new(&mut cape_bytes), ImageFormat::Png)
            .unwrap();

        let cape_prev = render_cape_preview_png(&cape_bytes).unwrap();
        let decoded_cape = image::load_from_memory(&cape_prev).unwrap().to_rgba8();
        assert_eq!(decoded_cape.dimensions(), (40, 64));
        assert_eq!(*decoded_cape.get_pixel(0, 0), Rgba([255, 0, 0, 255]));
    }
}
