use crate::minecraft::java::probe_java;
use crate::models::{AppEvent, JavaVendor, ManagedRuntime, TaskProgress};
use anyhow::{Context, Result, anyhow};
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;

pub struct RuntimeCatalogEntry {
    pub major: u32,
    pub mc_hint: &'static str,
}

pub const TEMURIN_CATALOG: [RuntimeCatalogEntry; 4] = [
    RuntimeCatalogEntry {
        major: 25,
        mc_hint: "Latest LTS",
    },
    RuntimeCatalogEntry {
        major: 21,
        mc_hint: "MC 1.20.5+",
    },
    RuntimeCatalogEntry {
        major: 17,
        mc_hint: "MC 1.17 – 1.20.4",
    },
    RuntimeCatalogEntry {
        major: 8,
        mc_hint: "MC <= 1.16.5",
    },
];

pub const ZULU_CATALOG: [RuntimeCatalogEntry; 3] = [
    RuntimeCatalogEntry {
        major: 21,
        mc_hint: "MC 1.20.5+",
    },
    RuntimeCatalogEntry {
        major: 17,
        mc_hint: "MC 1.17 – 1.20.4",
    },
    RuntimeCatalogEntry {
        major: 8,
        mc_hint: "MC <= 1.16.5",
    },
];

pub const GRAALVM_CATALOG: [RuntimeCatalogEntry; 3] = [
    RuntimeCatalogEntry {
        major: 25,
        mc_hint: "Latest LTS",
    },
    RuntimeCatalogEntry {
        major: 21,
        mc_hint: "MC 1.20.5+",
    },
    RuntimeCatalogEntry {
        major: 17,
        mc_hint: "MC 1.17 – 1.20.4",
    },
];

#[derive(Deserialize)]
struct AdoptiumAsset {
    binary: AdoptiumBinary,
}

#[derive(Deserialize)]
struct AdoptiumBinary {
    package: AdoptiumPackage,
}

#[derive(Deserialize)]
struct AdoptiumPackage {
    link: String,
}

#[derive(Deserialize)]
struct ZuluPackage {
    download_url: String,
}

pub fn temurin_api_url(major: u32) -> String {
    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x64"
    };
    format!(
        "https://api.adoptium.net/v3/assets/latest/{}/hotspot?architecture={}&image_type=jre&os={}&vendor=eclipse",
        major, arch, os
    )
}

pub fn zulu_api_url(major: u32) -> String {
    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "aarch64") {
        "arm"
    } else {
        "x86"
    };
    let archive_type = if cfg!(target_os = "windows") {
        "zip"
    } else {
        "tar.gz"
    };
    format!(
        "https://api.azul.com/metadata/v1/zulu/packages/?java_version={}&os={}&arch={}&hw_bitness=64&archive_type={}&java_package_type=jre&javafx_bundled=false&latest=true&release_status=ga",
        major, os, arch, archive_type
    )
}

pub async fn fetch_temurin_download_url(client: &Client, major: u32) -> Result<String> {
    let url = temurin_api_url(major);
    let assets: Vec<AdoptiumAsset> = client
        .get(&url)
        .send()
        .await
        .context("Failed to query Adoptium API")?
        .error_for_status()?
        .json()
        .await?;

    assets
        .into_iter()
        .next()
        .map(|a| a.binary.package.link)
        .ok_or_else(|| anyhow!("No Eclipse Temurin JRE {} release found", major))
}

pub async fn fetch_zulu_download_url(client: &Client, major: u32) -> Result<String> {
    let url = zulu_api_url(major);
    let packages: Vec<ZuluPackage> = client
        .get(&url)
        .send()
        .await
        .context("Failed to query Azul Zulu API")?
        .error_for_status()?
        .json()
        .await?;

    packages
        .into_iter()
        .next()
        .map(|p| p.download_url)
        .ok_or_else(|| anyhow!("No Azul Zulu JRE {} release found", major))
}

pub fn graalvm_download_url(major: u32) -> String {
    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x64"
    };
    let ext = if cfg!(target_os = "windows") {
        "zip"
    } else {
        "tar.gz"
    };
    if major == 17 {
        format!(
            "https://download.oracle.com/graalvm/17/archive/graalvm-jdk-17.0.12_{}-{}_bin.{}",
            os, arch, ext
        )
    } else {
        format!(
            "https://download.oracle.com/graalvm/{}/latest/graalvm-jdk-{}_{}-{}_bin.{}",
            major, major, os, arch, ext
        )
    }
}

pub async fn install_runtime(
    client: &Client,
    runtimes_dir: &Path,
    vendor: JavaVendor,
    major: u32,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<ManagedRuntime> {
    fs::create_dir_all(runtimes_dir).await?;
    let id = format!("{}-{}", vendor.slug(), major);

    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: format!("Resolving {} Java {}...", vendor.display_name(), major),
            current: 0,
            total: 1,
            done: false,
        }));
    }

    let download_url = match vendor {
        JavaVendor::Temurin => fetch_temurin_download_url(client, major).await?,
        JavaVendor::Zulu => fetch_zulu_download_url(client, major).await?,
        JavaVendor::GraalVM => graalvm_download_url(major),
    };

    let archive_path = runtimes_dir.join(format!("{}.zip", id));
    let part_path = runtimes_dir.join(format!("{}.zip.part", id));

    let resp = client
        .get(&download_url)
        .send()
        .await
        .with_context(|| format!("Failed to download {}", download_url))?
        .error_for_status()?;

    let total_bytes = resp.content_length().unwrap_or(0);
    let mut stream = resp.bytes_stream();
    let mut file = fs::File::create(&part_path).await?;
    let mut downloaded: u64 = 0;

    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        file.write_all(&bytes).await?;
        downloaded += bytes.len() as u64;

        if let Some(tx) = progress_tx {
            let cur_mb = downloaded / (1024 * 1024);
            let tot_mb = (total_bytes / (1024 * 1024)).max(1);
            let _ = tx.send(AppEvent::Progress(TaskProgress {
                label: format!("Downloading {} Java {} ({} MB)...", vendor.display_name(), major, cur_mb),
                current: cur_mb,
                total: tot_mb,
                done: false,
            }));
        }
    }
    file.flush().await?;
    drop(file);
    fs::rename(&part_path, &archive_path).await?;

    let target_dir = runtimes_dir.join(&id);
    if target_dir.exists() {
        fs::remove_dir_all(&target_dir).await?;
    }

    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: format!("Extracting {} Java {}...", vendor.display_name(), major),
            current: 1,
            total: 2,
            done: false,
        }));
    }

    let archive_clone = archive_path.clone();
    let target_clone = target_dir.clone();
    tokio::task::spawn_blocking(move || extract_zip_runtime(&archive_clone, &target_clone)).await??;
    let _ = fs::remove_file(&archive_path).await;

    let java_exe = find_java_exe_in_dir(&target_dir)
        .ok_or_else(|| anyhow!("Could not locate java executable inside extracted runtime"))?;

    let probed = probe_java(&java_exe);
    let (actual_major, raw_version) = probed
        .map(|p| (p.major_version, p.raw_version))
        .unwrap_or((major, major.to_string()));

    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: format!("Installed {} Java {}", vendor.display_name(), actual_major),
            current: 1,
            total: 1,
            done: true,
        }));
    }

    Ok(ManagedRuntime {
        id,
        vendor,
        major_version: actual_major,
        raw_version,
        java_exe,
        dir: target_dir,
    })
}

fn extract_zip_runtime(archive_path: &Path, target_dir: &Path) -> Result<()> {
    let file = std::fs::File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    std::fs::create_dir_all(target_dir)?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let out_path = target_dir.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)?;
        } else {
            if let Some(p) = out_path.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut out = std::fs::File::create(&out_path)?;
            std::io::copy(&mut entry, &mut out)?;
        }
    }
    Ok(())
}

fn find_java_exe_in_dir(dir: &Path) -> Option<PathBuf> {
    let exe_name = if cfg!(target_os = "windows") {
        "java.exe"
    } else {
        "java"
    };

    let direct = dir.join("bin").join(exe_name);
    if direct.is_file() {
        return Some(direct);
    }

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let candidate = path.join("bin").join(exe_name);
                if candidate.is_file() {
                    return Some(candidate);
                }
                let mac_candidate = path.join("Contents/Home/bin").join(exe_name);
                if mac_candidate.is_file() {
                    return Some(mac_candidate);
                }
            }
        }
    }
    None
}

pub fn scan_managed_runtimes(runtimes_dir: &Path) -> Vec<ManagedRuntime> {
    let mut results = Vec::new();
    let Ok(entries) = std::fs::read_dir(runtimes_dir) else {
        return results;
    };

    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Some(id) = dir.file_name().and_then(|n| n.to_str()).map(|s| s.to_string()) else {
            continue;
        };
        let Some(java_exe) = find_java_exe_in_dir(&dir) else {
            continue;
        };
        let vendor = if id.starts_with("zulu-") {
            JavaVendor::Zulu
        } else if id.starts_with("graalvm-") {
            JavaVendor::GraalVM
        } else {
            JavaVendor::Temurin
        };
        let fallback_major = id
            .split('-')
            .next_back()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(21);

        let (major_version, raw_version) = probe_java(&java_exe)
            .map(|p| (p.major_version, p.raw_version))
            .unwrap_or((fallback_major, fallback_major.to_string()));

        results.push(ManagedRuntime {
            id,
            vendor,
            major_version,
            raw_version,
            java_exe,
            dir,
        });
    }

    results.sort_by(|a, b| b.major_version.cmp(&a.major_version));
    results
}

pub fn delete_managed_runtime(dir: &Path) -> Result<()> {
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runtime_urls() {
        let t = temurin_api_url(21);
        assert!(t.contains("api.adoptium.net/v3/assets/latest/21/hotspot"));
        assert!(t.contains("image_type=jre"));

        let z = zulu_api_url(17);
        assert!(z.contains("api.azul.com/metadata/v1/zulu/packages/"));
        assert!(z.contains("java_version=17"));

        let g25 = graalvm_download_url(25);
        assert!(g25.contains("download.oracle.com/graalvm/25/latest/graalvm-jdk-25_"));
        let g21 = graalvm_download_url(21);
        assert!(g21.contains("download.oracle.com/graalvm/21/latest/graalvm-jdk-21_"));
        let g17 = graalvm_download_url(17);
        assert!(g17.contains("download.oracle.com/graalvm/17/archive/graalvm-jdk-17.0.12_"));
    }
}
