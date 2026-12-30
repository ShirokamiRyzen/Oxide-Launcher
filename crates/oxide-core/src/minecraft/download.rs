use crate::models::{AppEvent, TaskProgress};
use anyhow::{Context, Result, anyhow};
use reqwest::Client;
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::fs;
use tokio::io::AsyncWriteExt;
use tokio::sync::{Semaphore, mpsc};

#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub fallback_urls: Vec<String>,
}

/// Computes lowercase hex SHA-1 of a file on disk.
pub fn compute_sha1_sync(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    let mut hasher = Sha1::new();
    hasher.update(&bytes);
    Ok(hex::encode(hasher.finalize()))
}

pub async fn verify_sha1(path: &Path, expected_hex: &str) -> bool {
    if !path.exists() {
        return false;
    }
    let path_buf = path.to_path_buf();
    let expected = expected_hex.to_lowercase();
    tokio::task::spawn_blocking(move || {
        compute_sha1_sync(&path_buf)
            .map(|actual| actual == expected)
            .unwrap_or(false)
    })
    .await
    .unwrap_or(false)
}

pub async fn download_file(
    client: &Client,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
) -> Result<()> {
    if let Some(hash) = expected_sha1
        && verify_sha1(dest, hash).await
    {
        return Ok(());
    }

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).await?;
    }

    let resp = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("Request failed: {}", url))?;

    if !resp.status().is_success() {
        return Err(anyhow!("HTTP {} for {}", resp.status(), url));
    }

    let bytes = resp.bytes().await?;

    if let Some(expected) = expected_sha1 {
        let mut hasher = Sha1::new();
        hasher.update(&bytes);
        let actual = hex::encode(hasher.finalize());
        if actual != expected.to_lowercase() {
            return Err(anyhow!(
                "SHA-1 mismatch for {} (expected {}, got {})",
                dest.display(),
                expected,
                actual
            ));
        }
    }

    let tmp_path = dest.with_extension("part");
    let mut file = fs::File::create(&tmp_path).await?;
    file.write_all(&bytes).await?;
    file.flush().await?;
    drop(file);
    fs::rename(&tmp_path, dest).await?;
    Ok(())
}

pub async fn download_many(
    client: &Client,
    items: Vec<DownloadItem>,
    max_concurrent: usize,
    label: &str,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<()> {
    let total = items.len() as u64;
    if total == 0 {
        return Ok(());
    }

    let completed = Arc::new(AtomicU64::new(0));
    let sem = Arc::new(Semaphore::new(max_concurrent.max(1)));
    let mut handles = Vec::with_capacity(items.len());

    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: label.to_string(),
            current: 0,
            total,
            done: false,
        }));
    }

    for item in items {
        let permit = sem.clone().acquire_owned().await?;
        let client = client.clone();
        let completed = completed.clone();
        let tx = progress_tx.cloned();
        let label = label.to_string();

        handles.push(tokio::spawn(async move {
            let _permit = permit;
            let mut last_err = None;
            let mut urls = Vec::with_capacity(1 + item.fallback_urls.len());
            urls.push(item.url);
            urls.extend(item.fallback_urls);

            for u in urls {
                match download_file(&client, &u, &item.path, item.sha1.as_deref()).await {
                    Ok(()) => {
                        last_err = None;
                        break;
                    }
                    Err(e) => {
                        last_err = Some(e);
                    }
                }
            }

            if let Some(e) = last_err {
                return Err(e);
            }

            let cur = completed.fetch_add(1, Ordering::Relaxed) + 1;
            if let Some(tx) = tx {
                let _ = tx.send(AppEvent::Progress(TaskProgress {
                    label,
                    current: cur,
                    total,
                    done: cur >= total,
                }));
            }
            Ok(())
        }));
    }

    for handle in handles {
        handle.await??;
    }

    Ok(())
}
