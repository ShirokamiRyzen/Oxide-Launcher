use crate::config::{LauncherConfig, unique_instance_id};
use crate::minecraft::download::download_file;
use crate::models::{
    AppEvent, ContentType, Instance, LoaderType, MigratedMod, MigrationReport, SkippedMod,
    TaskProgress,
};
use crate::mods::modrinth::{check_updates, install_mod_with_deps};
use crate::mods::scan_content_dir;
use anyhow::Result;
use chrono::Utc;
use reqwest::Client;
use std::collections::HashSet;
use tokio::sync::mpsc;

/// Copies an existing instance to a new Minecraft version & loader, updating all Modrinth-recognized
/// mods, resource packs, and shader packs.
#[allow(clippy::too_many_arguments)]
pub async fn copy_and_update_instance(
    config: &LauncherConfig,
    client: &Client,
    source_instance: &Instance,
    new_name: String,
    target_mc_version: String,
    target_loader: LoaderType,
    target_loader_version: Option<String>,
    copy_options_txt: bool,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<(Instance, MigrationReport)> {
    let new_instance = Instance {
        id: unique_instance_id(&config.instances_dir(), &new_name),
        name: new_name.clone(),
        mc_version: target_mc_version.clone(),
        loader: target_loader,
        loader_version: target_loader_version,
        java_path: source_instance.java_path.clone(),
        ram_mb: source_instance.ram_mb,
        created_at: Utc::now().to_rfc3339(),
    };

    config.save_instance(&new_instance)?;
    let new_mc_dir = config.instance_mc_dir(&new_instance.id);
    let new_mods_dir = config.instance_mods_dir(&new_instance.id);
    std::fs::create_dir_all(&new_mc_dir)?;
    std::fs::create_dir_all(&new_mods_dir)?;

    if copy_options_txt {
        let src_mc = config.instance_mc_dir(&source_instance.id);
        for cfg_file in ["options.txt", "servers.dat"] {
            let src = src_mc.join(cfg_file);
            if src.exists() {
                let _ = std::fs::copy(src, new_mc_dir.join(cfg_file));
            }
        }
    }

    let source_mods = scan_content_dir(
        &config.instance_content_dir(&source_instance.id, ContentType::Mod),
        ContentType::Mod,
    )
    .into_iter()
    .filter(|m| m.enabled && !m.sha1.is_empty())
    .collect::<Vec<_>>();

    let hashes: Vec<String> = source_mods.iter().map(|m| m.sha1.clone()).collect();

    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: format!("Querying Modrinth for {} mods...", hashes.len()),
            current: 0,
            total: hashes.len().max(1) as u64,
            done: false,
        }));
    }

    let updates = check_updates(
        client,
        ContentType::Mod,
        &hashes,
        &target_mc_version,
        target_loader,
    )
    .await?;

    let mut updated = Vec::new();
    let mut skipped = Vec::new();
    let mut installed_projects = HashSet::new();
    let mut dependencies_added = Vec::new();
    let mut required_dep_projects = Vec::new();

    let total = source_mods.len() as u64;
    for (idx, m) in source_mods.iter().enumerate() {
        if let Some(new_ver) = updates.get(&m.sha1) {
            if let Some(file) = new_ver.primary_file() {
                let dest = new_mods_dir.join(&file.filename);
                match download_file(client, &file.url, &dest, Some(&file.hashes.sha1)).await {
                    Ok(()) => {
                        installed_projects.insert(new_ver.project_id.clone());
                        updated.push(MigratedMod {
                            new_filename: file.filename.clone(),
                            version_number: new_ver.version_number.clone(),
                        });
                        for dep in &new_ver.dependencies {
                            if dep.dependency_type == "required"
                                && let Some(pid) = &dep.project_id
                            {
                                required_dep_projects.push(pid.clone());
                            }
                        }
                    }
                    Err(e) => {
                        skipped.push(SkippedMod {
                            filename: m.filename.clone(),
                            reason: format!("Download failed: {}", e),
                        });
                    }
                }
            } else {
                skipped.push(SkippedMod {
                    filename: m.filename.clone(),
                    reason: "No downloadable file in Modrinth version".into(),
                });
            }
        } else {
            skipped.push(SkippedMod {
                filename: m.filename.clone(),
                reason: format!(
                    "No {} {} release on Modrinth",
                    target_mc_version,
                    target_loader.display_name()
                ),
            });
        }

        if let Some(tx) = progress_tx {
            let _ = tx.send(AppEvent::Progress(TaskProgress {
                label: format!("Migrating mods ({}/{})...", idx + 1, total),
                current: (idx + 1) as u64,
                total: total.max(1),
                done: false,
            }));
        }
    }

    // Install any missing required dependencies (e.g., Fabric API)
    for dep_pid in required_dep_projects {
        if installed_projects.contains(&dep_pid) {
            continue;
        }
        if let Ok(added) = install_mod_with_deps(
            client,
            ContentType::Mod,
            &dep_pid,
            &target_mc_version,
            target_loader,
            &new_mods_dir,
            progress_tx,
        )
        .await
        {
            installed_projects.insert(dep_pid);
            dependencies_added.extend(added);
        }
    }

    // Migrate & update Resource Packs and Shader Packs
    for (kind, tag) in [
        (ContentType::ResourcePack, "[RP]"),
        (ContentType::ShaderPack, "[Shader]"),
    ] {
        let src_dir = config.instance_content_dir(&source_instance.id, kind);
        let dst_dir = config.instance_content_dir(&new_instance.id, kind);
        let _ = std::fs::create_dir_all(&dst_dir);
        let items = scan_content_dir(&src_dir, kind);
        if items.is_empty() {
            continue;
        }
        let pack_hashes: Vec<String> = items
            .iter()
            .filter(|i| !i.sha1.is_empty())
            .map(|i| i.sha1.clone())
            .collect();
        let pack_updates = check_updates(
            client,
            kind,
            &pack_hashes,
            &target_mc_version,
            target_loader,
        )
        .await
        .unwrap_or_default();

        for item in items {
            if let Some(new_ver) = pack_updates.get(&item.sha1)
                && let Some(file) = new_ver.primary_file()
            {
                let dest = dst_dir.join(&file.filename);
                if download_file(client, &file.url, &dest, Some(&file.hashes.sha1))
                    .await
                    .is_ok()
                {
                    updated.push(MigratedMod {
                        new_filename: format!("{} {}", tag, file.filename),
                        version_number: new_ver.version_number.clone(),
                    });
                    continue;
                }
            }
            // Fallback: copy local/unrecognized pack directly so user keeps custom packs
            let dest = dst_dir.join(&item.filename);
            if std::fs::copy(&item.path, &dest).is_ok() {
                updated.push(MigratedMod {
                    new_filename: format!("{} {}", tag, item.filename),
                    version_number: "copied".into(),
                });
            }
        }
    }

    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: "Migration complete".into(),
            current: total.max(1),
            total: total.max(1),
            done: true,
        }));
    }

    let report = MigrationReport {
        new_instance_name: new_name,
        target_mc_version,
        target_loader,
        updated,
        skipped,
        dependencies_added,
    };

    Ok((new_instance, report))
}
