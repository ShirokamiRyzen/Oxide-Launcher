use crate::config::LauncherConfig;
use crate::minecraft::download::{DownloadItem, download_file, download_many};
use crate::models::{AppEvent, McVersionEntry};
use anyhow::{Context, Result, anyhow};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::fs;
use tokio::sync::mpsc;

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Deserialize)]
struct VersionManifest {
    versions: Vec<McVersionEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MojangVersionJson {
    pub id: String,
    pub main_class: String,
    pub assets: Option<String>,
    pub asset_index: Option<AssetIndexInfo>,
    pub downloads: Option<VersionDownloads>,
    #[serde(default)]
    pub libraries: Vec<MojangLibrary>,
    pub arguments: Option<VersionArguments>,
    pub minecraft_arguments: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexInfo {
    pub id: String,
    pub sha1: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionDownloads {
    pub client: Option<DownloadArtifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadArtifact {
    pub path: Option<String>,
    pub sha1: Option<String>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MojangLibrary {
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    pub url: Option<String>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    pub natives: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryDownloads {
    pub artifact: Option<DownloadArtifact>,
    pub classifiers: Option<HashMap<String, DownloadArtifact>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub action: String,
    pub os: Option<OsRule>,
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionArguments {
    #[serde(default)]
    pub game: Vec<serde_json::Value>,
    #[serde(default)]
    pub jvm: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct AssetIndexFile {
    objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Deserialize)]
struct AssetObject {
    hash: String,
}

pub fn current_os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

pub fn current_arch() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x86"
    }
}

/// Evaluates Mojang `rules` array for the current OS, architecture, and launcher features.
pub fn rules_allow(rules: &[Rule]) -> bool {
    if rules.is_empty() {
        return true;
    }
    let os_name = current_os_name();
    let arch = current_arch();
    let mut allowed = false;

    for rule in rules {
        let os_ok = match &rule.os {
            None => true,
            Some(os) => {
                let name_ok = os.name.as_deref().is_none_or(|n| n == os_name);
                let arch_ok = os.arch.as_deref().is_none_or(|a| a == arch);
                name_ok && arch_ok
            }
        };
        let features_ok = match &rule.features {
            None => true,
            // We do not enable demo, quick-play, or Mojang-arg custom-resolution (we pass --width/--height directly).
            Some(map) => map.values().all(|&required| !required),
        };
        if os_ok && features_ok {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

/// Converts Maven coordinates (`group:artifact:version[:classifier][@ext]`) to a relative path.
pub fn maven_coord_to_path(coord: &str) -> Option<String> {
    let (base, ext) = match coord.split_once('@') {
        Some((b, e)) => (b, e),
        None => (coord, "jar"),
    };
    let parts: Vec<&str> = base.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let group_path = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let classifier = parts.get(3).copied();

    let filename = match classifier {
        Some(c) if !c.is_empty() => format!("{}-{}-{}.{}", artifact, version, c, ext),
        _ => format!("{}-{}.{}", artifact, version, ext),
    };

    Some(format!(
        "{}/{}/{}/{}",
        group_path, artifact, version, filename
    ))
}

pub async fn fetch_version_manifest(
    client: &Client,
    config: &LauncherConfig,
) -> Result<Vec<McVersionEntry>> {
    let cache_path = config.meta_dir().join("version_manifest_v2.json");
    let json_text = match client.get(MANIFEST_URL).send().await {
        Ok(resp) if resp.status().is_success() => {
            let text = resp.text().await?;
            let _ = fs::create_dir_all(config.meta_dir()).await;
            let _ = fs::write(&cache_path, &text).await;
            text
        }
        _ => fs::read_to_string(&cache_path)
            .await
            .context("Failed to fetch Mojang version manifest and no cache found")?,
    };

    let manifest: VersionManifest = serde_json::from_str(&json_text)?;
    Ok(manifest.versions)
}

pub async fn ensure_vanilla_version(
    client: &Client,
    config: &LauncherConfig,
    mc_version: &str,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<MojangVersionJson> {
    let version_dir = config.versions_dir().join(mc_version);
    let json_path = version_dir.join(format!("{}.json", mc_version));

    let version_json: MojangVersionJson = if json_path.exists() {
        let raw = fs::read_to_string(&json_path).await?;
        serde_json::from_str(&raw)?
    } else {
        let manifest = fetch_version_manifest(client, config).await?;
        let entry = manifest
            .into_iter()
            .find(|v| v.id == mc_version)
            .ok_or_else(|| anyhow!("Minecraft version {} not found in manifest", mc_version))?;
        let raw = client.get(&entry.url).send().await?.text().await?;
        fs::create_dir_all(&version_dir).await?;
        fs::write(&json_path, &raw).await?;
        serde_json::from_str(&raw)?
    };

    // 1. Client JAR
    if let Some(client_dl) = version_json.downloads.as_ref().and_then(|d| d.client.as_ref()) {
        let jar_path = version_dir.join(format!("{}.jar", mc_version));
        download_file(
            client,
            &client_dl.url,
            &jar_path,
            client_dl.sha1.as_deref(),
        )
        .await?;
    }

    // 2. Libraries + Natives
    let mut items = Vec::new();
    let os_name = current_os_name();
    for lib in &version_json.libraries {
        if !rules_allow(&lib.rules) {
            continue;
        }
        if let Some(dl) = &lib.downloads {
            if let Some(art) = &dl.artifact {
                let rel = art
                    .path
                    .clone()
                    .or_else(|| maven_coord_to_path(&lib.name))
                    .unwrap_or_default();
                if !rel.is_empty() {
                    items.push(DownloadItem {
                        url: art.url.clone(),
                        path: config.libraries_dir().join(&rel),
                        sha1: art.sha1.clone(),
                        fallback_urls: vec![],
                    });
                }
            }
            if let Some(natives_map) = &lib.natives
                && let Some(classifier_tpl) = natives_map.get(os_name)
                && let Some(classifiers) = &dl.classifiers
            {
                let key = classifier_tpl.replace(
                    "${arch}",
                    if cfg!(target_pointer_width = "64") {
                        "64"
                    } else {
                        "32"
                    },
                );
                if let Some(nat_art) = classifiers.get(&key) {
                    let rel = nat_art
                        .path
                        .clone()
                        .unwrap_or_else(|| format!("natives/{}-{}.jar", lib.name.replace(':', "_"), key));
                    items.push(DownloadItem {
                        url: nat_art.url.clone(),
                        path: config.libraries_dir().join(&rel),
                        sha1: nat_art.sha1.clone(),
                        fallback_urls: vec![],
                    });
                }
            }
        }
    }

    download_many(
        client,
        items,
        config.max_concurrent_downloads,
        &format!("Downloading {} libraries...", mc_version),
        progress_tx,
    )
    .await?;

    // 3. Asset Index & Objects
    if let Some(asset_idx) = &version_json.asset_index {
        let idx_path = config
            .assets_dir()
            .join("indexes")
            .join(format!("{}.json", asset_idx.id));
        download_file(client, &asset_idx.url, &idx_path, Some(&asset_idx.sha1)).await?;

        let idx_raw = fs::read_to_string(&idx_path).await?;
        let parsed: AssetIndexFile = serde_json::from_str(&idx_raw)?;
        let mut asset_items = Vec::with_capacity(parsed.objects.len());
        for obj in parsed.objects.into_values() {
            let prefix = &obj.hash[0..2];
            let url = format!("https://resources.download.minecraft.net/{}/{}", prefix, obj.hash);
            let path: PathBuf = config
                .assets_dir()
                .join("objects")
                .join(prefix)
                .join(&obj.hash);
            asset_items.push(DownloadItem {
                url,
                path,
                sha1: Some(obj.hash),
                fallback_urls: vec![],
            });
        }

        download_many(
            client,
            asset_items,
            config.max_concurrent_downloads,
            &format!("Downloading {} assets...", mc_version),
            progress_tx,
        )
        .await?;
    }

    Ok(version_json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_maven_coord_to_path() {
        assert_eq!(
            maven_coord_to_path("net.fabricmc:fabric-loader:0.16.10").as_deref(),
            Some("net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar")
        );
        assert_eq!(
            maven_coord_to_path("net.neoforged:neoforge:21.1.77:universal").as_deref(),
            Some("net/neoforged/neoforge/21.1.77/neoforge-21.1.77-universal.jar")
        );
    }

    #[test]
    fn test_rules_allow() {
        assert!(rules_allow(&[]));
        let win_only = vec![Rule {
            action: "allow".into(),
            os: Some(OsRule {
                name: Some("windows".into()),
                arch: None,
            }),
            features: None,
        }];
        assert_eq!(rules_allow(&win_only), cfg!(target_os = "windows"));

        let mut qp = HashMap::new();
        qp.insert("is_quick_play_singleplayer".into(), true);
        let qp_rule = vec![Rule {
            action: "allow".into(),
            os: None,
            features: Some(qp),
        }];
        assert!(!rules_allow(&qp_rule));

        let mut demo = HashMap::new();
        demo.insert("is_demo_user".into(), true);
        let demo_rule = vec![Rule {
            action: "allow".into(),
            os: None,
            features: Some(demo),
        }];
        assert!(!rules_allow(&demo_rule));
    }
}
