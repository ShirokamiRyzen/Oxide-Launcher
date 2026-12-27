use crate::minecraft::download::download_file;
use crate::models::{
    AppEvent, ContentType, LoaderType, MediaFrame, ModrinthCategory, ModrinthHit,
    ModrinthProjectDetail, ModrinthSearchResponse, ModrinthSort, ModrinthVersion, TaskProgress,
};
use anyhow::{Context, Result, anyhow};
use image::AnimationDecoder;
use image::ImageFormat;
use image::imageops::FilterType;
use reqwest::Client;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::io::Cursor;
use std::path::Path;
use std::pin::Pin;
use tokio::sync::mpsc;

const MODRINTH_API: &str = "https://api.modrinth.com/v2";
const USER_AGENT: &str = concat!(
    "Oxide-Launcher/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/oxide-launcher)"
);

#[derive(Serialize)]
struct UpdateFilesRequest<'a> {
    hashes: &'a [String],
    algorithm: &'a str,
    loaders: Vec<&'a str>,
    game_versions: Vec<&'a str>,
}

#[derive(Serialize)]
struct LookupFilesRequest<'a> {
    hashes: &'a [String],
    algorithm: &'a str,
}

#[allow(clippy::too_many_arguments)]
pub async fn search_mods(
    client: &Client,
    kind: ContentType,
    query: &str,
    mc_version: &str,
    loader: LoaderType,
    sort: ModrinthSort,
    category: ModrinthCategory,
    offset: u32,
    limit: u32,
) -> Result<(Vec<ModrinthHit>, u64)> {
    let mut facets: Vec<Vec<String>> = vec![
        vec![format!("project_type:{}", kind.project_type())],
        vec![format!("versions:{}", mc_version)],
    ];
    if kind == ContentType::Mod {
        if let Some(slug) = loader.modrinth_slug() {
            facets.push(vec![format!("categories:{}", slug)]);
        }
        if let Some(cat_slug) = category.slug() {
            facets.push(vec![format!("categories:{}", cat_slug)]);
        }
    }
    let facets_json = serde_json::to_string(&facets)?;

    let resp: ModrinthSearchResponse = client
        .get(format!("{}/search", MODRINTH_API))
        .header("User-Agent", USER_AGENT)
        .query(&[
            ("query", query),
            ("facets", &facets_json),
            ("index", sort.api_value()),
            ("offset", &offset.to_string()),
            ("limit", &limit.to_string()),
        ])
        .send()
        .await
        .context("Modrinth search request failed")?
        .error_for_status()?
        .json()
        .await?;

    Ok((resp.hits, resp.total_hits))
}

pub async fn get_project_detail(
    client: &Client,
    project_id: &str,
) -> Result<ModrinthProjectDetail> {
    let detail: ModrinthProjectDetail = client
        .get(format!("{}/project/{}", MODRINTH_API, project_id))
        .header("User-Agent", USER_AGENT)
        .send()
        .await
        .context("Failed to fetch Modrinth project detail")?
        .error_for_status()?
        .json()
        .await?;
    Ok(detail)
}

/// Downloads a Modrinth icon URL and converts it to a tiny 48x48 PNG thumbnail.
pub async fn fetch_icon_thumbnail(client: &Client, url: &str) -> Result<Vec<u8>> {
    let bytes = client
        .get(url)
        .header("User-Agent", USER_AGENT)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    let rendered = tokio::task::spawn_blocking(move || -> Result<Vec<u8>> {
        let img = image::load_from_memory(&bytes)?;
        let resized = img.resize_exact(48, 48, FilterType::Triangle);
        let mut out = Vec::new();
        resized.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)?;
        Ok(out)
    })
    .await??;

    Ok(rendered)
}

/// Downloads an image or animated GIF for mod overview / gallery and decodes it to RGBA frames.
pub async fn fetch_media_frames(client: &Client, url: &str) -> Result<Vec<MediaFrame>> {
    let lower_url = url.to_ascii_lowercase();
    if lower_url.ends_with(".svg") || lower_url.contains(".svg?") {
        return Err(anyhow!("SVG images are not supported"));
    }

    let resp = client
        .get(url)
        .header("User-Agent", USER_AGENT)
        .send()
        .await?
        .error_for_status()?;

    if let Some(ct) = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    {
        let ct_low = ct.to_ascii_lowercase();
        if ct_low.contains("svg") || ct_low.contains("text/html") || ct_low.starts_with("video/") {
            return Err(anyhow!("Unsupported media content-type: {}", ct));
        }
    }

    if let Some(len) = resp.content_length()
        && len > 15 * 1024 * 1024
    {
        return Err(anyhow!("Media file too large (>15 MB)"));
    }

    let bytes = resp.bytes().await?;
    if bytes.len() > 15 * 1024 * 1024 {
        return Err(anyhow!("Media file too large (>15 MB)"));
    }

    let frames = tokio::task::spawn_blocking(move || -> Result<Vec<MediaFrame>> {
        const MAX_GIF_FRAMES: usize = 24;
        let is_gif = bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a");
        if is_gif {
            let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(bytes.as_ref()))?;
            let mut out: Vec<MediaFrame> = Vec::with_capacity(MAX_GIF_FRAMES);
            let mut stride: usize = 1;
            let mut pending_delay: u32 = 0;

            for (idx, frame_res) in decoder.into_frames().enumerate() {
                let frame = frame_res?;
                let (num, den) = frame.delay().numer_denom_ms();
                let raw_ms = if den == 0 { 100 } else { num / den };
                let frame_delay = if raw_ms == 0 { 100 } else { raw_ms.clamp(40, 3000) };

                if idx % stride != 0 {
                    pending_delay = pending_delay.saturating_add(frame_delay).min(3000);
                    continue;
                }

                if out.len() >= MAX_GIF_FRAMES {
                    // Decimate existing frames by half and fold skipped delays so 100% of GIF duration is preserved in O(24) RAM
                    let mut decimated = Vec::with_capacity(MAX_GIF_FRAMES);
                    let mut i = 0;
                    while i < out.len() {
                        let mut kept = out[i].clone();
                        if i + 1 < out.len() {
                            kept.delay_ms = kept
                                .delay_ms
                                .saturating_add(out[i + 1].delay_ms)
                                .min(3000);
                        }
                        decimated.push(kept);
                        i += 2;
                    }
                    out = decimated;
                    stride = stride.saturating_mul(2);
                    if idx % stride != 0 {
                        pending_delay = pending_delay.saturating_add(frame_delay).min(3000);
                        continue;
                    }
                }

                let mut rgba_img = frame.into_buffer();
                if rgba_img.width() > 440 || rgba_img.height() > 250 {
                    rgba_img = image::DynamicImage::ImageRgba8(rgba_img)
                        .resize(440, 250, FilterType::Triangle)
                        .to_rgba8();
                }
                let (width, height) = rgba_img.dimensions();
                let total_delay = frame_delay.saturating_add(pending_delay).clamp(40, 3000);
                pending_delay = 0;
                out.push(MediaFrame {
                    rgba: rgba_img.into_raw(),
                    width,
                    height,
                    delay_ms: total_delay,
                });
            }
            if out.is_empty() {
                return Err(anyhow!("Empty GIF"));
            }
            return Ok(out);
        }

        let img = image::load_from_memory(&bytes)?;
        let resized = if img.width() > 600 || img.height() > 360 {
            img.resize(600, 360, FilterType::Triangle)
        } else {
            img
        };
        let rgba_img = resized.to_rgba8();
        let (width, height) = rgba_img.dimensions();
        Ok(vec![MediaFrame {
            rgba: rgba_img.into_raw(),
            width,
            height,
            delay_ms: 0,
        }])
    })
    .await??;

    Ok(frames)
}

pub async fn get_project_versions(
    client: &Client,
    kind: ContentType,
    project_id: &str,
    mc_version: &str,
    loader: LoaderType,
) -> Result<Vec<ModrinthVersion>> {
    let game_versions = serde_json::to_string(&[mc_version])?;
    let mut req = client
        .get(format!("{}/project/{}/version", MODRINTH_API, project_id))
        .header("User-Agent", USER_AGENT)
        .query(&[("game_versions", game_versions)]);

    if kind == ContentType::Mod
        && let Some(slug) = loader.modrinth_slug()
    {
        let loaders = serde_json::to_string(&[slug])?;
        req = req.query(&[("loaders", loaders)]);
    }

    let mut versions: Vec<ModrinthVersion> = req
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    versions.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    Ok(versions)
}

pub async fn get_version_by_id(client: &Client, version_id: &str) -> Result<ModrinthVersion> {
    let v: ModrinthVersion = client
        .get(format!("{}/version/{}", MODRINTH_API, version_id))
        .header("User-Agent", USER_AGENT)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(v)
}

pub async fn install_specific_version(
    client: &Client,
    kind: ContentType,
    version: &ModrinthVersion,
    mc_version: &str,
    loader: LoaderType,
    dest_dir: &Path,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<Vec<String>> {
    let file = version
        .primary_file()
        .ok_or_else(|| anyhow!("No downloadable file in version {}", version.version_number))?;

    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: format!("Installing {}...", file.filename),
            current: 0,
            total: 1,
            done: false,
        }));
    }

    std::fs::create_dir_all(dest_dir)?;
    let dest = dest_dir.join(&file.filename);
    download_file(client, &file.url, &dest, Some(&file.hashes.sha1)).await?;

    let mut installed = vec![file.filename.clone()];
    if kind == ContentType::Mod {
        let mut visited = HashSet::new();
        visited.insert(version.project_id.clone());

        for dep in &version.dependencies {
            if dep.dependency_type == "required" {
                let dep_pid = if let Some(pid) = &dep.project_id {
                    Some(pid.clone())
                } else if let Some(vid) = &dep.version_id {
                    get_version_by_id(client, vid).await.ok().map(|v| v.project_id)
                } else {
                    None
                };
                if let Some(pid) = dep_pid {
                    let _ = install_recursive(
                        client,
                        kind,
                        pid,
                        mc_version.to_string(),
                        loader,
                        dest_dir.to_path_buf(),
                        &mut visited,
                        &mut installed,
                        progress_tx.cloned(),
                    )
                    .await;
                }
            }
        }
    }

    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: format!("Installed {}", file.filename),
            current: 1,
            total: 1,
            done: true,
        }));
    }

    Ok(installed)
}

/// Installs the recommended FPS optimization pack (Sodium, Lithium, FerriteCore, ImmediatelyFast),
/// gracefully skipping any mod that does not have a build for the target MC version/loader.
pub async fn install_fps_pack(
    client: &Client,
    mc_version: &str,
    loader: LoaderType,
    mods_dir: &Path,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<Vec<String>> {
    let mut installed = Vec::new();
    for slug in ["sodium", "lithium", "ferrite-core", "immediatelyfast"] {
        if let Ok(files) = install_mod_with_deps(
            client,
            ContentType::Mod,
            slug,
            mc_version,
            loader,
            mods_dir,
            progress_tx,
        )
        .await
        {
            installed.extend(files);
        }
    }
    Ok(installed)
}

pub async fn install_mod_with_deps(
    client: &Client,
    kind: ContentType,
    project_id: &str,
    mc_version: &str,
    loader: LoaderType,
    dest_dir: &Path,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<Vec<String>> {
    std::fs::create_dir_all(dest_dir)?;
    let mut visited = HashSet::new();
    let mut installed_names = Vec::new();
    install_recursive(
        client,
        kind,
        project_id.to_string(),
        mc_version.to_string(),
        loader,
        dest_dir.to_path_buf(),
        &mut visited,
        &mut installed_names,
        progress_tx.cloned(),
    )
    .await?;
    Ok(installed_names)
}

#[allow(clippy::too_many_arguments)]
fn install_recursive<'a>(
    client: &'a Client,
    kind: ContentType,
    project_id: String,
    mc_version: String,
    loader: LoaderType,
    dest_dir: std::path::PathBuf,
    visited: &'a mut HashSet<String>,
    installed: &'a mut Vec<String>,
    progress_tx: Option<mpsc::UnboundedSender<AppEvent>>,
) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
    Box::pin(async move {
        if !visited.insert(project_id.clone()) {
            return Ok(());
        }

        let versions =
            get_project_versions(client, kind, &project_id, &mc_version, loader).await?;
        let latest = versions
            .iter()
            .find(|v| v.version_type == "release")
            .cloned()
            .or_else(|| versions.into_iter().next())
            .ok_or_else(|| anyhow!("No compatible version found for {}", project_id))?;

        let file = latest
            .primary_file()
            .ok_or_else(|| anyhow!("No downloadable file for {}", project_id))?
            .clone();

        if let Some(tx) = &progress_tx {
            let _ = tx.send(AppEvent::Progress(TaskProgress {
                label: format!("Installing {}...", file.filename),
                current: 0,
                total: 1,
                done: false,
            }));
        }

        let dest = dest_dir.join(&file.filename);
        download_file(client, &file.url, &dest, Some(&file.hashes.sha1)).await?;
        installed.push(file.filename.clone());

        if let Some(tx) = &progress_tx {
            let _ = tx.send(AppEvent::Progress(TaskProgress {
                label: format!("Installed {}", file.filename),
                current: 1,
                total: 1,
                done: true,
            }));
        }

        if kind == ContentType::Mod {
            for dep in latest.dependencies {
                if dep.dependency_type == "required" {
                    let dep_proj_id = if let Some(pid) = dep.project_id {
                        Some(pid)
                    } else if let Some(vid) = dep.version_id {
                        get_version_by_id(client, &vid).await.ok().map(|v| v.project_id)
                    } else {
                        None
                    };

                    if let Some(pid) = dep_proj_id {
                        let _ = install_recursive(
                            client,
                            kind,
                            pid,
                            mc_version.clone(),
                            loader,
                            dest_dir.clone(),
                            visited,
                            installed,
                            progress_tx.clone(),
                        )
                        .await;
                    }
                }
            }
        }

        Ok(())
    })
}

/// Checks Modrinth for updates matching `hashes` for a target `mc_version` and `loader`.
pub async fn check_updates(
    client: &Client,
    kind: ContentType,
    hashes: &[String],
    mc_version: &str,
    loader: LoaderType,
) -> Result<HashMap<String, ModrinthVersion>> {
    if hashes.is_empty() {
        return Ok(HashMap::new());
    }
    let loaders = match kind {
        ContentType::Mod => {
            let Some(slug) = loader.modrinth_slug() else {
                return Ok(HashMap::new());
            };
            vec![slug]
        }
        ContentType::ResourcePack => vec!["minecraft"],
        ContentType::ShaderPack => vec!["iris", "optifine", "canvas"],
    };

    let body = UpdateFilesRequest {
        hashes,
        algorithm: "sha1",
        loaders,
        game_versions: vec![mc_version],
    };

    let map: HashMap<String, ModrinthVersion> = client
        .post(format!("{}/version_files/update", MODRINTH_API))
        .header("User-Agent", USER_AGENT)
        .json(&body)
        .send()
        .await
        .context("Modrinth update check failed")?
        .error_for_status()?
        .json()
        .await?;

    Ok(map)
}

/// Resolves installed file SHA-1 hashes to their exact Modrinth version metadata.
pub async fn lookup_versions_by_hashes(
    client: &Client,
    hashes: &[String],
) -> Result<HashMap<String, ModrinthVersion>> {
    if hashes.is_empty() {
        return Ok(HashMap::new());
    }
    let body = LookupFilesRequest {
        hashes,
        algorithm: "sha1",
    };
    let map: HashMap<String, ModrinthVersion> = client
        .post(format!("{}/version_files", MODRINTH_API))
        .header("User-Agent", USER_AGENT)
        .json(&body)
        .send()
        .await
        .context("Modrinth hash lookup failed")?
        .error_for_status()?
        .json()
        .await?;
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_search_response() {
        let raw = r#"{
            "hits": [{
                "project_id": "AANobbMI",
                "slug": "sodium",
                "title": "Sodium",
                "description": "Modern rendering engine",
                "downloads": 123456,
                "author": "jellysquid3"
            }],
            "total_hits": 1
        }"#;
        let parsed: ModrinthSearchResponse = serde_json::from_str(raw).unwrap();
        assert_eq!(parsed.hits.len(), 1);
        assert_eq!(parsed.hits[0].slug, "sodium");
    }
}
