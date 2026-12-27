use crate::config::LauncherConfig;
use crate::minecraft::download::{DownloadItem, download_file, download_many};
use crate::minecraft::loaders::LoaderProfile;
use crate::minecraft::mojang::{MojangLibrary, MojangVersionJson, maven_coord_to_path, rules_allow};
use crate::models::{AppEvent, LoaderType, TaskProgress};
use anyhow::{Context, Result, anyhow};
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::process::Command;
use tokio::fs;
use tokio::sync::mpsc;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Debug, Deserialize)]
struct NeoForgeVersionsResp {
    versions: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct InstallProfile {
    #[serde(default)]
    libraries: Vec<MojangLibrary>,
    #[serde(default)]
    data: HashMap<String, DataEntry>,
    #[serde(default)]
    processors: Vec<ProcessorEntry>,
    #[serde(rename = "versionInfo")]
    version_info: Option<MojangVersionJson>,
}

#[derive(Debug, Deserialize)]
struct DataEntry {
    client: String,
}

#[derive(Debug, Deserialize)]
struct ProcessorEntry {
    #[serde(default)]
    sides: Vec<String>,
    jar: String,
    #[serde(default)]
    classpath: Vec<String>,
    #[serde(default)]
    args: Vec<String>,
}

pub async fn fetch_versions(
    client: &Client,
    loader: LoaderType,
    mc_version: &str,
) -> Result<Vec<String>> {
    match loader {
        LoaderType::Forge => fetch_forge_versions(client, mc_version).await,
        LoaderType::NeoForge => fetch_neoforge_versions(client, mc_version).await,
        _ => Err(anyhow!("Not a Forge/NeoForge loader")),
    }
}

async fn fetch_forge_versions(client: &Client, mc_version: &str) -> Result<Vec<String>> {
    let url = "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";
    let xml = client
        .get(url)
        .send()
        .await
        .context("Failed to fetch Forge maven-metadata.xml")?
        .text()
        .await?;

    let prefix = format!("{}-", mc_version);
    let mut reader = quick_xml::Reader::from_str(&xml);
    reader.config_mut().trim_text(true);
    let mut in_version = false;
    let mut versions = Vec::new();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(e)) if e.name().as_ref() == b"version" => {
                in_version = true;
            }
            Ok(quick_xml::events::Event::End(e)) if e.name().as_ref() == b"version" => {
                in_version = false;
            }
            Ok(quick_xml::events::Event::Text(e)) if in_version => {
                if let Ok(txt) = e.unescape() {
                    let v = txt.trim().to_string();
                    if v.starts_with(&prefix) {
                        versions.push(v);
                    }
                }
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Err(e) => return Err(anyhow!("XML parse error: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    versions.reverse();
    Ok(versions)
}

async fn fetch_neoforge_versions(client: &Client, mc_version: &str) -> Result<Vec<String>> {
    let url = "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";
    let resp: NeoForgeVersionsResp = client
        .get(url)
        .send()
        .await
        .context("Failed to fetch NeoForge versions")?
        .json()
        .await?;

    // Derive NeoForge prefix from MC version:
    // - 1.21.1 -> 21.1., 1.21 -> 21.0., 1.20.4 -> 20.4.
    // - 26.1 / 26.1.1 -> 26.1.
    let parts: Vec<&str> = mc_version.split('.').collect();
    let prefix = if parts.len() >= 3 && parts[0] == "1" {
        format!("{}.{}.", parts[1], parts[2])
    } else if parts.len() == 2 && parts[0] == "1" {
        format!("{}.0.", parts[1])
    } else if parts.len() >= 2 && parts[0].parse::<u32>().is_ok_and(|m| m >= 2) {
        format!("{}.{}.", parts[0], parts[1])
    } else {
        String::new()
    };

    let mut filtered: Vec<String> = if prefix.is_empty() {
        resp.versions
    } else {
        resp.versions
            .into_iter()
            .filter(|v| v.starts_with(&prefix))
            .collect()
    };
    filtered.reverse();
    Ok(filtered)
}

pub async fn ensure_loader(
    client: &Client,
    config: &LauncherConfig,
    loader: LoaderType,
    mc_version: &str,
    loader_version: &str,
    java_path: &Path,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<LoaderProfile> {
    let slug = match loader {
        LoaderType::Forge => "forge",
        LoaderType::NeoForge => "neoforge",
        _ => return Err(anyhow!("Not a Forge/NeoForge loader")),
    };

    let work_dir = config
        .versions_dir()
        .join(format!("{}-{}", slug, loader_version));
    fs::create_dir_all(&work_dir).await?;
    let installer_path = work_dir.join("installer.jar");

    let installer_url = match loader {
        LoaderType::Forge => format!(
            "https://maven.minecraftforge.net/net/minecraftforge/forge/{0}/forge-{0}-installer.jar",
            loader_version
        ),
        LoaderType::NeoForge => format!(
            "https://maven.neoforged.net/releases/net/neoforged/neoforge/{0}/neoforge-{0}-installer.jar",
            loader_version
        ),
        _ => unreachable!(),
    };

    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: format!("Downloading {} installer...", loader.display_name()),
            current: 0,
            total: 1,
            done: false,
        }));
    }

    download_file(client, &installer_url, &installer_path, None).await?;

    // Extract install_profile.json, version.json, and embedded maven/ files synchronously
    let libraries_dir = config.libraries_dir();
    let inst_clone = installer_path.clone();
    let work_clone = work_dir.clone();
    let libs_clone = libraries_dir.clone();

    let (install_profile, version_json) = tokio::task::spawn_blocking(move || {
        extract_installer_metadata(&inst_clone, &work_clone, &libs_clone)
    })
    .await??;

    // Collect all libraries from install_profile + version_json
    let mut all_libs = Vec::new();
    all_libs.extend(install_profile.libraries.iter().cloned());
    all_libs.extend(version_json.libraries.iter().cloned());

    let mut download_items = Vec::new();
    for lib in &all_libs {
        if !rules_allow(&lib.rules) {
            continue;
        }
        let rel = lib
            .downloads
            .as_ref()
            .and_then(|d| d.artifact.as_ref())
            .and_then(|a| a.path.clone())
            .or_else(|| maven_coord_to_path(&lib.name));

        let Some(rel_path) = rel else { continue };
        let dest = libraries_dir.join(&rel_path);
        if dest.exists() {
            continue;
        }

        let primary_url = lib
            .downloads
            .as_ref()
            .and_then(|d| d.artifact.as_ref())
            .map(|a| a.url.clone())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| format!("https://maven.minecraftforge.net/{}", rel_path));

        let sha1 = lib
            .downloads
            .as_ref()
            .and_then(|d| d.artifact.as_ref())
            .and_then(|a| a.sha1.clone());

        download_items.push(DownloadItem {
            url: primary_url,
            path: dest,
            sha1,
            fallback_urls: vec![
                format!("https://maven.neoforged.net/releases/{}", rel_path),
                format!("https://maven.minecraftforge.net/{}", rel_path),
                format!("https://libraries.minecraft.net/{}", rel_path),
                format!("https://repo1.maven.org/maven2/{}", rel_path),
            ],
        });
    }

    download_many(
        client,
        download_items,
        config.max_concurrent_downloads,
        &format!("Downloading {} libraries...", loader.display_name()),
        progress_tx,
    )
    .await?;

    // Run Forge/NeoForge processors once
    let marker = work_dir.join(".processors_done");
    if !install_profile.processors.is_empty() && !marker.exists() {
        if let Some(tx) = progress_tx {
            let _ = tx.send(AppEvent::Progress(TaskProgress {
                label: format!("Running {} processors...", loader.display_name()),
                current: 0,
                total: install_profile.processors.len() as u64,
                done: false,
            }));
        }

        let mc_jar = config
            .versions_dir()
            .join(mc_version)
            .join(format!("{}.jar", mc_version));
        let java_bin = java_path.to_path_buf();
        let root_dir = config.data_dir.clone();
        let tx_clone = progress_tx.cloned();

        tokio::task::spawn_blocking(move || {
            run_processors(
                &install_profile,
                &java_bin,
                &installer_path,
                &work_dir,
                &libraries_dir,
                &mc_jar,
                &root_dir,
                tx_clone.as_ref(),
            )
        })
        .await??;

        fs::write(&marker, b"ok").await?;
    }

    let mut jvm_args = Vec::new();
    let mut game_args = Vec::new();
    if let Some(args) = &version_json.arguments {
        for v in &args.jvm {
            if let Some(s) = v.as_str() {
                jvm_args.push(s.to_string());
            }
        }
        for v in &args.game {
            if let Some(s) = v.as_str() {
                game_args.push(s.to_string());
            }
        }
    } else if let Some(mc_args) = &version_json.minecraft_arguments {
        for part in mc_args.split_whitespace() {
            game_args.push(part.to_string());
        }
    }

    Ok(LoaderProfile {
        main_class: version_json.main_class,
        libraries: version_json.libraries,
        jvm_args,
        game_args,
    })
}

fn extract_installer_metadata(
    installer_path: &Path,
    work_dir: &Path,
    libraries_dir: &Path,
) -> Result<(InstallProfile, MojangVersionJson)> {
    let file = std::fs::File::open(installer_path)?;
    let mut archive = zip::ZipArchive::new(file)?;

    let mut profile_str = String::new();
    {
        let mut entry = archive
            .by_name("install_profile.json")
            .context("Missing install_profile.json in installer")?;
        entry.read_to_string(&mut profile_str)?;
    }
    let install_profile: InstallProfile = serde_json::from_str(&profile_str)?;

    let version_json: MojangVersionJson = if let Ok(mut entry) = archive.by_name("version.json") {
        let mut s = String::new();
        entry.read_to_string(&mut s)?;
        serde_json::from_str(&s)?
    } else if let Some(vi) = install_profile.version_info.clone() {
        vi
    } else {
        return Err(anyhow!(
            "Installer has neither version.json nor install_profile.versionInfo"
        ));
    };

    // Extract embedded maven/ entries & data/client.lzma
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_string();
        if entry.is_dir() {
            continue;
        }
        if let Some(rel) = name.strip_prefix("maven/") {
            let dest = libraries_dir.join(rel);
            if !dest.exists() {
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut out = std::fs::File::create(&dest)?;
                std::io::copy(&mut entry, &mut out)?;
            }
        } else if name.starts_with("data/") {
            let dest = work_dir.join(&name);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create(&dest)?;
            std::io::copy(&mut entry, &mut out)?;
        }
    }

    Ok((install_profile, version_json))
}

#[allow(clippy::too_many_arguments)]
fn run_processors(
    profile: &InstallProfile,
    java_path: &Path,
    installer_path: &Path,
    work_dir: &Path,
    libraries_dir: &Path,
    mc_jar: &Path,
    root_dir: &Path,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<()> {
    let mut data_vars: HashMap<String, String> = HashMap::new();
    data_vars.insert(
        "MINECRAFT_JAR".into(),
        mc_jar.to_string_lossy().to_string(),
    );
    data_vars.insert("SIDE".into(), "client".into());
    data_vars.insert(
        "ROOT".into(),
        root_dir.to_string_lossy().to_string(),
    );
    data_vars.insert(
        "INSTALLER".into(),
        installer_path.to_string_lossy().to_string(),
    );
    data_vars.insert(
        "LIBRARY_DIR".into(),
        libraries_dir.to_string_lossy().to_string(),
    );

    for (k, entry) in &profile.data {
        let val = resolve_data_value(&entry.client, work_dir, libraries_dir);
        data_vars.insert(k.clone(), val);
    }

    let sep = if cfg!(target_os = "windows") { ";" } else { ":" };
    let total = profile.processors.len() as u64;

    for (idx, proc_entry) in profile.processors.iter().enumerate() {
        if !proc_entry.sides.is_empty() && !proc_entry.sides.iter().any(|s| s == "client") {
            continue;
        }

        let jar_rel = maven_coord_to_path(&proc_entry.jar)
            .ok_or_else(|| anyhow!("Invalid processor jar coord: {}", proc_entry.jar))?;
        let jar_path = libraries_dir.join(&jar_rel);
        let main_class = read_jar_main_class(&jar_path)?;

        let mut cp_entries = vec![jar_path.to_string_lossy().to_string()];
        for cp_coord in &proc_entry.classpath {
            if let Some(rel) = maven_coord_to_path(cp_coord) {
                cp_entries.push(libraries_dir.join(rel).to_string_lossy().to_string());
            }
        }
        let classpath = cp_entries.join(sep);

        let args: Vec<String> = proc_entry
            .args
            .iter()
            .map(|a| substitute_processor_arg(a, &data_vars, libraries_dir))
            .collect();

        let mut cmd = Command::new(java_path);
        cmd.arg("-cp").arg(&classpath).arg(&main_class).args(&args);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000);

        let output = cmd.output().with_context(|| {
            format!("Failed to execute processor {}", main_class)
        })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            return Err(anyhow!(
                "Processor {} failed ({}): {}\n{}",
                main_class,
                output.status,
                stderr,
                stdout
            ));
        }

        if let Some(tx) = progress_tx {
            let _ = tx.send(AppEvent::Progress(TaskProgress {
                label: format!("Running processor {}/{}...", idx + 1, total),
                current: (idx + 1) as u64,
                total,
                done: idx + 1 == total as usize,
            }));
        }
    }

    Ok(())
}

fn resolve_data_value(raw: &str, work_dir: &Path, libraries_dir: &Path) -> String {
    if raw.starts_with('[') && raw.ends_with(']') {
        let coord = &raw[1..raw.len() - 1];
        if let Some(rel) = maven_coord_to_path(coord) {
            return libraries_dir.join(rel).to_string_lossy().to_string();
        }
    }
    if raw.starts_with('\'') && raw.ends_with('\'') && raw.len() >= 2 {
        return raw[1..raw.len() - 1].to_string();
    }
    if let Some(stripped) = raw.strip_prefix('/') {
        return work_dir.join(stripped).to_string_lossy().to_string();
    }
    raw.to_string()
}

fn substitute_processor_arg(
    arg: &str,
    vars: &HashMap<String, String>,
    libraries_dir: &Path,
) -> String {
    if arg.starts_with('[') && arg.ends_with(']') {
        let coord = &arg[1..arg.len() - 1];
        if let Some(rel) = maven_coord_to_path(coord) {
            return libraries_dir.join(rel).to_string_lossy().to_string();
        }
    }
    let mut out = arg.to_string();
    for (k, v) in vars {
        let placeholder = format!("{{{}}}", k);
        if out.contains(&placeholder) {
            out = out.replace(&placeholder, v);
        }
    }
    out
}

fn read_jar_main_class(jar_path: &Path) -> Result<String> {
    let file = std::fs::File::open(jar_path)
        .with_context(|| format!("Missing processor jar: {}", jar_path.display()))?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut manifest = archive.by_name("META-INF/MANIFEST.MF")?;
    let mut content = String::new();
    manifest.read_to_string(&mut content)?;

    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Main-Class:") {
            return Ok(rest.trim().to_string());
        }
    }
    Err(anyhow!(
        "No Main-Class in manifest of {}",
        jar_path.display()
    ))
}
