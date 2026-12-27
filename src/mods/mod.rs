pub mod migrate;
pub mod modrinth;

use crate::minecraft::download::compute_sha1_sync;
use crate::models::{ContentType, InstalledMod};
use anyhow::Result;
use std::path::Path;

/// Scans an instance content folder (`mods/`, `resourcepacks/`, or `shaderpacks/`).
pub fn scan_content_dir(dir: &Path, kind: ContentType) -> Vec<InstalledMod> {
    let mut results = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return results;
    };

    let ext = kind.file_ext();
    let disabled_ext = format!("{}.disabled", ext);

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(filename) = path.file_name().and_then(|n| n.to_str()).map(|s| s.to_string()) else {
            continue;
        };

        let enabled = if filename.ends_with(ext) {
            true
        } else if filename.ends_with(&disabled_ext) {
            false
        } else {
            continue;
        };

        let sha1 = compute_sha1_sync(&path).unwrap_or_default();
        let display_name = filename
            .trim_end_matches(".disabled")
            .trim_end_matches(ext)
            .to_string();

        results.push(InstalledMod {
            filename,
            path,
            sha1,
            enabled,
            name: display_name,
            project_id: None,
            installed_version_id: None,
            update_available: None,
        });
    }

    results.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    results
}

pub fn toggle_mod_enabled(mod_item: &InstalledMod) -> Result<()> {
    let new_path = if mod_item.enabled {
        mod_item.path.with_file_name(format!("{}.disabled", mod_item.filename))
    } else {
        let stripped = mod_item.filename.trim_end_matches(".disabled");
        mod_item.path.with_file_name(stripped)
    };
    std::fs::rename(&mod_item.path, new_path)?;
    Ok(())
}

pub fn delete_mod(mod_item: &InstalledMod) -> Result<()> {
    if mod_item.path.exists() {
        std::fs::remove_file(&mod_item.path)?;
    }
    Ok(())
}
