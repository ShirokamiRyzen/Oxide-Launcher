use crate::config::LauncherConfig;
use crate::minecraft::download::{DownloadItem, download_many};
use crate::minecraft::loaders::LoaderProfile;
use crate::minecraft::mojang::{MojangLibrary, maven_coord_to_path};
use crate::models::{AppEvent, LoaderType};
use anyhow::{Context, Result, anyhow};
use reqwest::Client;
use serde::Deserialize;
use tokio::fs;
use tokio::sync::mpsc;

#[derive(Debug, Deserialize)]
struct MetaLoaderEntry {
    loader: MetaLoaderInfo,
}

#[derive(Debug, Deserialize)]
struct MetaLoaderInfo {
    version: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FabricProfileJson {
    main_class: String,
    libraries: Vec<FabricLib>,
    arguments: Option<FabricArgs>,
}

#[derive(Debug, Deserialize)]
struct FabricLib {
    name: String,
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FabricArgs {
    #[serde(default)]
    jvm: Vec<serde_json::Value>,
    #[serde(default)]
    game: Vec<serde_json::Value>,
}

fn meta_base(loader: LoaderType) -> Result<&'static str> {
    match loader {
        LoaderType::Fabric => Ok("https://meta.fabricmc.net/v2"),
        LoaderType::Quilt => Ok("https://meta.quiltmc.org/v3"),
        _ => Err(anyhow!("Not a Fabric/Quilt loader")),
    }
}

fn default_maven_base(loader: LoaderType) -> &'static str {
    match loader {
        LoaderType::Quilt => "https://maven.quiltmc.org/repository/release/",
        _ => "https://maven.fabricmc.net/",
    }
}

pub async fn fetch_versions(
    client: &Client,
    loader: LoaderType,
    mc_version: &str,
) -> Result<Vec<String>> {
    let base = meta_base(loader)?;
    let url = format!("{}/versions/loader/{}", base, mc_version);
    let entries: Vec<MetaLoaderEntry> = client
        .get(&url)
        .send()
        .await
        .with_context(|| format!("Failed to fetch {} versions", loader.display_name()))?
        .json()
        .await?;

    Ok(entries.into_iter().map(|e| e.loader.version).collect())
}

pub async fn ensure_loader(
    client: &Client,
    config: &LauncherConfig,
    loader: LoaderType,
    mc_version: &str,
    loader_version: &str,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<LoaderProfile> {
    let base = meta_base(loader)?;
    let default_repo = default_maven_base(loader);
    let profile_dir = config.versions_dir().join(format!(
        "{}-{}-{}",
        loader.display_name().to_lowercase(),
        mc_version,
        loader_version
    ));
    let profile_path = profile_dir.join("profile.json");

    let profile: FabricProfileJson = if profile_path.exists() {
        let raw = fs::read_to_string(&profile_path).await?;
        serde_json::from_str(&raw)?
    } else {
        let url = format!(
            "{}/versions/loader/{}/{}/profile/json",
            base, mc_version, loader_version
        );
        let raw = client
            .get(&url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        fs::create_dir_all(&profile_dir).await?;
        fs::write(&profile_path, &raw).await?;
        serde_json::from_str(&raw)?
    };

    let mut download_items = Vec::new();
    let mut libraries = Vec::new();

    for lib in profile.libraries {
        if let Some(rel_path) = maven_coord_to_path(&lib.name) {
            let repo = lib
                .url
                .as_deref()
                .unwrap_or(default_repo)
                .trim_end_matches('/');
            let url = format!("{}/{}", repo, rel_path);
            let dest = config.libraries_dir().join(&rel_path);
            download_items.push(DownloadItem {
                url,
                path: dest,
                sha1: None,
                fallback_urls: vec![
                    format!("https://maven.fabricmc.net/{}", rel_path),
                    format!("https://maven.quiltmc.org/repository/release/{}", rel_path),
                    format!("https://repo1.maven.org/maven2/{}", rel_path),
                    format!("https://libraries.minecraft.net/{}", rel_path),
                ],
            });
            libraries.push(MojangLibrary {
                name: lib.name,
                downloads: None,
                url: lib.url,
                rules: vec![],
                natives: None,
            });
        }
    }

    download_many(
        client,
        download_items,
        config.max_concurrent_downloads,
        &format!("Downloading {} libraries...", loader.display_name()),
        progress_tx,
    )
    .await?;

    let mut jvm_args = Vec::new();
    let mut game_args = Vec::new();
    if let Some(args) = profile.arguments {
        for v in args.jvm {
            if let Some(s) = v.as_str() {
                jvm_args.push(s.to_string());
            }
        }
        for v in args.game {
            if let Some(s) = v.as_str() {
                game_args.push(s.to_string());
            }
        }
    }

    Ok(LoaderProfile {
        main_class: profile.main_class,
        libraries,
        jvm_args,
        game_args,
    })
}
