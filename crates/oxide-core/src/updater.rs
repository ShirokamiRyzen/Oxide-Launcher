use crate::minecraft::download::download_file;
use crate::models::{AppEvent, GithubRelease, TaskProgress};
use anyhow::{Context, Result, anyhow};
use reqwest::Client;
use std::path::PathBuf;
use tokio::sync::mpsc;

pub const RELEASES_WEB_URL: &str = "https://github.com/ShirokamiRyzen/Oxide-Launcher/releases";
const RELEASES_API_URL: &str =
    "https://api.github.com/repos/ShirokamiRyzen/Oxide-Launcher/releases";

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn parse_semver(tag: &str) -> (u64, u64, u64) {
    let clean = tag.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next().unwrap_or(clean);
    let mut parts = core.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

pub fn is_newer_version(remote_tag: &str, current: &str) -> bool {
    parse_semver(remote_tag) > parse_semver(current)
}

/// Fetches all published GitHub releases for Oxide-Launcher (newest first).
pub async fn fetch_github_releases(client: &Client) -> Result<Vec<GithubRelease>> {
    let resp = client
        .get(RELEASES_API_URL)
        .header("Accept", "application/vnd.github+json")
        .query(&[("per_page", "30")])
        .send()
        .await
        .context("Failed to contact GitHub Releases")?;

    if !resp.status().is_success() {
        return Err(anyhow!(
            "GitHub Releases returned HTTP {}",
            resp.status().as_u16()
        ));
    }

    let mut releases: Vec<GithubRelease> = resp
        .json()
        .await
        .context("Failed to parse GitHub Releases JSON")?;
    releases.retain(|r| !r.draft);
    Ok(releases)
}

/// Downloads a release installer/asset into the system temp directory.
pub async fn download_update_installer(
    client: &Client,
    url: &str,
    filename: &str,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<PathBuf> {
    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: format!("Downloading {}...", filename),
            current: 0,
            total: 1,
            done: false,
        }));
    }

    let dest = std::env::temp_dir().join(filename);
    download_file(client, url, &dest, None).await?;

    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: format!("Downloaded {}", filename),
            current: 1,
            total: 1,
            done: true,
        }));
    }

    Ok(dest)
}

/// Removes previously downloaded `Oxide-Installer-*.exe` files from the temp directory.
pub fn cleanup_temp_installers() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str())
            && name.starts_with("Oxide-Installer-")
            && name.ends_with(".exe")
        {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_and_compare_semver() {
        assert_eq!(parse_semver("v0.1.0"), (0, 1, 0));
        assert_eq!(parse_semver("0.2.5-beta.1"), (0, 2, 5));
        assert!(is_newer_version("v0.2.0", "0.1.0"));
        assert!(is_newer_version("v1.0.0", "0.9.9"));
        assert!(!is_newer_version("v0.1.0", "0.1.0"));
        assert!(!is_newer_version("v0.0.9", "0.1.0"));
    }
}
