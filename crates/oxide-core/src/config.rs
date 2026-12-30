use crate::models::{Account, AppEvent, ContentType, Instance, JvmPreset, LoaderType, TaskProgress};
use anyhow::{Context, Result, anyhow};
#[cfg(not(target_os = "android"))]
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

pub const ANDROID_DEFAULT_DATA_DIR: &str = "/storage/emulated/0/oxide-data";

fn default_window_width() -> u32 {
    1280
}
fn default_window_height() -> u32 {
    720
}
fn default_high_priority() -> bool {
    true
}

/// Persistent launcher configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherConfig {
    pub data_dir: PathBuf,
    #[serde(default)]
    pub runtime_dir: Option<PathBuf>,
    pub java_path: Option<String>,
    pub default_ram_mb: u32,
    pub max_concurrent_downloads: usize,
    #[serde(default = "default_window_width")]
    pub window_width: u32,
    #[serde(default = "default_window_height")]
    pub window_height: u32,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default)]
    pub jvm_preset: JvmPreset,
    #[serde(default = "default_high_priority")]
    pub high_priority: bool,
    #[serde(default = "default_high_priority")]
    pub prefer_dgpu: bool,
    #[serde(default = "default_high_priority")]
    pub hide_on_launch: bool,
    #[serde(default)]
    pub custom_jvm_args: String,
    #[serde(default = "default_high_priority")]
    pub discord_rpc: bool,
    #[serde(default)]
    pub discord_client_id: String,
    pub accounts: Vec<Account>,
    pub active_account_id: Option<String>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        #[cfg(target_os = "android")]
        {
            Self {
                data_dir: PathBuf::from(ANDROID_DEFAULT_DATA_DIR),
                runtime_dir: None,
                java_path: None,
                default_ram_mb: 2048,
                max_concurrent_downloads: 8,
                window_width: default_window_width(),
                window_height: default_window_height(),
                fullscreen: false,
                jvm_preset: JvmPreset::OptimizedG1,
                high_priority: false,
                prefer_dgpu: false,
                hide_on_launch: false,
                custom_jvm_args: String::new(),
                discord_rpc: false,
                discord_client_id: String::new(),
                accounts: Vec::new(),
                active_account_id: None,
            }
        }

        #[cfg(not(target_os = "android"))]
        {
            let data_dir = ProjectDirs::from("com", "oxide", "OxideLauncher")
                .map(|p| p.data_dir().to_path_buf())
                .unwrap_or_else(|| PathBuf::from("./oxide-data"));

            Self {
                data_dir,
                runtime_dir: None,
                java_path: None,
                default_ram_mb: 4096,
                max_concurrent_downloads: 8,
                window_width: default_window_width(),
                window_height: default_window_height(),
                fullscreen: false,
                jvm_preset: JvmPreset::OptimizedG1,
                high_priority: true,
                prefer_dgpu: true,
                hide_on_launch: true,
                custom_jvm_args: String::new(),
                discord_rpc: true,
                discord_client_id: String::new(),
                accounts: Vec::new(),
                active_account_id: None,
            }
        }
    }
}

impl LauncherConfig {
    pub fn config_file_path() -> PathBuf {
        #[cfg(target_os = "android")]
        {
            PathBuf::from(ANDROID_DEFAULT_DATA_DIR).join("config.json")
        }

        #[cfg(not(target_os = "android"))]
        {
            ProjectDirs::from("com", "oxide", "OxideLauncher")
                .map(|p| p.config_dir().join("config.json"))
                .unwrap_or_else(|| PathBuf::from("./oxide-config.json"))
        }
    }

    pub fn load_from_data_dir(data_dir: &Path, runtime_dir: Option<PathBuf>) -> Self {
        let config_path = data_dir.join("config.json");
        if let Ok(raw) = fs::read_to_string(&config_path)
            && let Ok(mut cfg) = serde_json::from_str::<LauncherConfig>(&raw)
        {
            cfg.data_dir = data_dir.to_path_buf();
            if runtime_dir.is_some() {
                cfg.runtime_dir = runtime_dir;
            }
            return cfg;
        }
        let mut cfg = Self::default();
        cfg.data_dir = data_dir.to_path_buf();
        cfg.runtime_dir = runtime_dir;
        let _ = cfg.save_to(&config_path);
        cfg
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json).with_context(|| format!("Failed to write {}", path.display()))?;
        Ok(())
    }

    pub fn load() -> Self {
        let path = Self::config_file_path();
        if let Ok(raw) = fs::read_to_string(&path)
            && let Ok(cfg) = serde_json::from_str::<LauncherConfig>(&raw)
        {
            return cfg;
        }
        let mut cfg = Self::default();
        if let Some(installer_data_dir) = read_installer_data_dir() {
            cfg.data_dir = installer_data_dir;
        }
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::config_file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&path, json).with_context(|| format!("Failed to write {}", path.display()))?;
        Ok(())
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        fs::create_dir_all(self.instances_dir())?;
        fs::create_dir_all(self.libraries_dir())?;
        fs::create_dir_all(self.assets_dir().join("indexes"))?;
        fs::create_dir_all(self.assets_dir().join("objects"))?;
        fs::create_dir_all(self.versions_dir())?;
        fs::create_dir_all(self.meta_dir())?;
        fs::create_dir_all(self.tools_dir())?;
        fs::create_dir_all(self.natives_root_dir())?;
        fs::create_dir_all(self.runtimes_dir())?;
        fs::create_dir_all(self.skins_dir())?;
        Ok(())
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.data_dir.join("home")
    }

    pub fn instance_dir(&self, instance_id: &str) -> PathBuf {
        self.instances_dir().join(instance_id)
    }

    pub fn instance_mc_dir(&self, instance_id: &str) -> PathBuf {
        self.instance_dir(instance_id)
    }

    pub fn instance_mods_dir(&self, instance_id: &str) -> PathBuf {
        self.instance_mc_dir(instance_id).join("mods")
    }

    pub fn instance_content_dir(&self, instance_id: &str, kind: ContentType) -> PathBuf {
        self.instance_mc_dir(instance_id).join(kind.folder_name())
    }

    pub fn libraries_dir(&self) -> PathBuf {
        self.data_dir.join("libraries")
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.data_dir.join("assets")
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.data_dir.join("versions")
    }

    pub fn meta_dir(&self) -> PathBuf {
        self.data_dir.join("meta")
    }

    pub fn tools_dir(&self) -> PathBuf {
        self.data_dir.join("tools")
    }

    pub fn natives_root_dir(&self) -> PathBuf {
        self.data_dir.join("natives")
    }

    pub fn natives_dir(&self, instance_id: &str) -> PathBuf {
        self.natives_root_dir().join(instance_id)
    }

    pub fn runtimes_dir(&self) -> PathBuf {
        self.runtime_dir
            .clone()
            .unwrap_or_else(|| self.data_dir.join("runtimes"))
    }

    pub fn skins_dir(&self) -> PathBuf {
        self.meta_dir().join("skins")
    }

    pub fn active_account(&self) -> Option<&Account> {
        let active_id = self.active_account_id.as_ref()?;
        self.accounts.iter().find(|a| &a.id == active_id)
    }

    pub fn load_instances(&self) -> Vec<Instance> {
        self.migrate_legacy_instances();
        let mut instances = Vec::new();
        let Ok(entries) = fs::read_dir(self.instances_dir()) else {
            return instances;
        };
        for entry in entries.flatten() {
            let meta_path = entry.path().join("instance.json");
            if let Ok(raw) = fs::read_to_string(&meta_path)
                && let Ok(inst) = serde_json::from_str::<Instance>(&raw)
            {
                instances.push(inst);
            }
        }
        instances.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        instances
    }

    pub fn save_instance(&self, instance: &Instance) -> Result<()> {
        let dir = self.instance_dir(&instance.id);
        fs::create_dir_all(&dir)?;
        fs::create_dir_all(self.instance_mods_dir(&instance.id))?;
        fs::create_dir_all(self.instance_content_dir(&instance.id, ContentType::ResourcePack))?;
        fs::create_dir_all(self.instance_content_dir(&instance.id, ContentType::ShaderPack))?;
        let meta_path = dir.join("instance.json");
        let json = serde_json::to_string_pretty(instance)?;
        fs::write(meta_path, json)?;
        Ok(())
    }

    pub fn delete_instance(&self, instance_id: &str) -> Result<()> {
        let dir = self.instance_dir(instance_id);
        let deleted_meta = fs::read_to_string(dir.join("instance.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<Instance>(&raw).ok());

        if dir.exists() {
            fs::remove_dir_all(dir)?;
        }
        let natives = self.natives_dir(instance_id);
        if natives.exists() {
            let _ = fs::remove_dir_all(natives);
        }

        if let Some(deleted) = deleted_meta {
            let remaining = self.load_instances();
            self.cleanup_unused_version_files(&deleted, &remaining);
        }
        Ok(())
    }

    fn cleanup_unused_version_files(&self, deleted: &Instance, remaining: &[Instance]) {
        if !remaining.iter().any(|i| i.mc_version == deleted.mc_version) {
            let ver_dir = self.versions_dir().join(&deleted.mc_version);
            if ver_dir.exists() {
                let _ = fs::remove_dir_all(ver_dir);
            }
        }

        if let Some(lv) = &deleted.loader_version {
            match deleted.loader {
                LoaderType::Fabric | LoaderType::Quilt => {
                    let still_used = remaining.iter().any(|i| {
                        i.loader == deleted.loader
                            && i.mc_version == deleted.mc_version
                            && i.loader_version.as_deref() == Some(lv.as_str())
                    });
                    if !still_used {
                        let loader_dir = self.versions_dir().join(format!(
                            "{}-{}-{}",
                            deleted.loader.display_name().to_lowercase(),
                            deleted.mc_version,
                            lv
                        ));
                        if loader_dir.exists() {
                            let _ = fs::remove_dir_all(loader_dir);
                        }
                    }
                }
                LoaderType::Forge | LoaderType::NeoForge => {
                    let still_used = remaining.iter().any(|i| {
                        i.loader == deleted.loader
                            && i.loader_version.as_deref() == Some(lv.as_str())
                    });
                    if !still_used {
                        let slug = match deleted.loader {
                            LoaderType::Forge => "forge",
                            LoaderType::NeoForge => "neoforge",
                            _ => unreachable!(),
                        };
                        let loader_dir =
                            self.versions_dir().join(format!("{}-{}", slug, lv));
                        if loader_dir.exists() {
                            let _ = fs::remove_dir_all(loader_dir);
                        }
                    }
                }
                LoaderType::Vanilla => {}
            }
        }
    }

    /// Migrates legacy `instances/<slug-hash>/.minecraft/` folders to `home/<clean-name>/`.
    fn migrate_legacy_instances(&self) {
        let legacy_root = self.data_dir.join("instances");
        if !legacy_root.is_dir() {
            return;
        }
        let Ok(entries) = fs::read_dir(&legacy_root) else {
            return;
        };
        let _ = fs::create_dir_all(self.instances_dir());

        for entry in entries.flatten() {
            let old_dir = entry.path();
            if !old_dir.is_dir() {
                continue;
            }
            let meta_path = old_dir.join("instance.json");
            let Ok(raw) = fs::read_to_string(&meta_path) else {
                continue;
            };
            let Ok(mut inst) = serde_json::from_str::<Instance>(&raw) else {
                continue;
            };

            let new_id = unique_instance_id(&self.instances_dir(), &inst.name);
            let new_dir = self.instance_dir(&new_id);
            if fs::create_dir_all(&new_dir).is_err() {
                continue;
            }

            let old_mc = old_dir.join(".minecraft");
            if old_mc.is_dir()
                && let Ok(mc_entries) = fs::read_dir(&old_mc)
            {
                for mc_item in mc_entries.flatten() {
                    let src = mc_item.path();
                    let dst = new_dir.join(mc_item.file_name());
                    if fs::rename(&src, &dst).is_err() {
                        if src.is_dir() {
                            let mut c = 0;
                            let _ = copy_dir_recursive(&src, &dst, &mut c, None);
                            let _ = fs::remove_dir_all(&src);
                        } else {
                            let _ = fs::copy(&src, &dst);
                            let _ = fs::remove_file(&src);
                        }
                    }
                }
            }

            inst.id = new_id;
            let _ = self.save_instance(&inst);
            let _ = fs::remove_dir_all(&old_dir);
        }

        if fs::read_dir(&legacy_root)
            .map(|mut d| d.next().is_none())
            .unwrap_or(false)
        {
            let _ = fs::remove_dir(&legacy_root);
        }
    }
}

pub fn unique_instance_id(home_dir: &Path, name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let base = cleaned.trim().trim_matches('.').trim();
    let base = if base.is_empty() { "Instance" } else { base };

    if !home_dir.join(base).exists() {
        return base.to_string();
    }
    let mut n = 2u32;
    loop {
        let candidate = format!("{} ({})", base, n);
        if !home_dir.join(&candidate).exists() {
            return candidate;
        }
        n += 1;
    }
}

#[derive(Deserialize)]
struct InstallerPathsFile {
    data_dir: Option<PathBuf>,
}

fn read_installer_data_dir() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let raw = fs::read_to_string(exe_dir.join("oxide-paths.json")).ok()?;
    let parsed: InstallerPathsFile = serde_json::from_str(&raw).ok()?;
    parsed.data_dir.filter(|p| !p.as_os_str().is_empty())
}

const DATA_SUBFOLDERS: [&str; 9] = [
    "home",
    "instances",
    "libraries",
    "assets",
    "versions",
    "meta",
    "tools",
    "natives",
    "runtimes",
];

/// Moves launcher data subfolders from `old_dir` to `new_dir`.
/// Uses instant rename on the same drive, falling back to recursive copy + delete across drives.
pub fn move_data_directory(
    old_dir: &Path,
    new_dir: &Path,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<()> {
    let old_canon = fs::canonicalize(old_dir).unwrap_or_else(|_| old_dir.to_path_buf());
    fs::create_dir_all(new_dir)?;
    let new_canon = fs::canonicalize(new_dir).unwrap_or_else(|_| new_dir.to_path_buf());

    if old_canon == new_canon {
        return Err(anyhow!("New data directory is the same as the current one"));
    }
    if new_canon.starts_with(&old_canon) {
        return Err(anyhow!(
            "Cannot move data directory into a subfolder of itself"
        ));
    }

    let mut moved_count: u64 = 0;
    for sub in DATA_SUBFOLDERS {
        let src = old_dir.join(sub);
        if !src.exists() {
            continue;
        }
        let dst = new_dir.join(sub);

        // Fast path: same-volume rename when destination subfolder does not exist yet
        if !dst.exists() && fs::rename(&src, &dst).is_ok() {
            moved_count += 1;
            if let Some(tx) = progress_tx {
                let _ = tx.send(AppEvent::Progress(TaskProgress {
                    label: format!("Moved {}", sub),
                    current: moved_count,
                    total: DATA_SUBFOLDERS.len() as u64,
                    done: false,
                }));
            }
            continue;
        }

        copy_dir_recursive(&src, &dst, &mut moved_count, progress_tx)?;
        fs::remove_dir_all(&src)?;
    }

    if let Some(tx) = progress_tx {
        let _ = tx.send(AppEvent::Progress(TaskProgress {
            label: "Data directory moved".into(),
            current: 1,
            total: 1,
            done: true,
        }));
    }

    Ok(())
}

fn copy_dir_recursive(
    src: &Path,
    dst: &Path,
    moved_count: &mut u64,
    progress_tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&src_path, &dst_path, moved_count, progress_tx)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
            *moved_count += 1;
            if (*moved_count).is_multiple_of(25)
                && let Some(tx) = progress_tx
            {
                let _ = tx.send(AppEvent::Progress(TaskProgress {
                    label: format!("Moving game files ({} files)...", moved_count),
                    current: *moved_count,
                    total: *moved_count + 25,
                    done: false,
                }));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_backward_compat_defaults() {
        let legacy_json = r#"{
            "data_dir": "C:/oxide",
            "java_path": null,
            "default_ram_mb": 4096,
            "max_concurrent_downloads": 8,
            "accounts": [],
            "active_account_id": null
        }"#;
        let cfg: LauncherConfig = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(cfg.window_width, 1280);
        assert_eq!(cfg.window_height, 720);
        assert!(!cfg.fullscreen);
        assert!(cfg.discord_rpc);
        assert!(cfg.discord_client_id.is_empty());
    }

    #[test]
    fn test_move_data_directory() {
        let base = std::env::temp_dir().join(format!("oxide_move_test_{}", uuid::Uuid::new_v4()));
        let old_dir = base.join("old");
        let new_dir = base.join("new");
        let inst_file = old_dir.join("home").join("26.4.1 Fabric").join("instance.json");
        fs::create_dir_all(inst_file.parent().unwrap()).unwrap();
        fs::write(&inst_file, r#"{"id":"26.4.1 Fabric"}"#).unwrap();

        // Moving into a subfolder of itself must fail
        let sub_target = old_dir.join("nested");
        assert!(move_data_directory(&old_dir, &sub_target, None).is_err());

        // Moving to a sibling folder must succeed and clean up old subfolder
        move_data_directory(&old_dir, &new_dir, None).unwrap();
        assert!(new_dir.join("home").join("26.4.1 Fabric").join("instance.json").exists());
        assert!(!old_dir.join("home").exists());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_unique_instance_id_without_hash() {
        let base = std::env::temp_dir().join(format!("oxide_id_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();
        assert_eq!(unique_instance_id(&base, "26.4.1 Fabric"), "26.4.1 Fabric");
        fs::create_dir_all(base.join("26.4.1 Fabric")).unwrap();
        assert_eq!(
            unique_instance_id(&base, "26.4.1 Fabric"),
            "26.4.1 Fabric (2)"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_delete_instance_cleans_unused_versions() {
        let base = std::env::temp_dir().join(format!("oxide_del_test_{}", uuid::Uuid::new_v4()));
        let mut cfg = LauncherConfig::default();
        cfg.data_dir = base.clone();
        cfg.ensure_dirs().unwrap();

        let inst1 = Instance {
            id: "1.21.4 Fabric".into(),
            name: "1.21.4 Fabric".into(),
            mc_version: "1.21.4".into(),
            loader: LoaderType::Fabric,
            loader_version: Some("0.16.10".into()),
            java_path: None,
            ram_mb: None,
            created_at: String::new(),
        };
        let inst2 = Instance {
            id: "1.21.4 Vanilla".into(),
            name: "1.21.4 Vanilla".into(),
            mc_version: "1.21.4".into(),
            loader: LoaderType::Vanilla,
            loader_version: None,
            java_path: None,
            ram_mb: None,
            created_at: String::new(),
        };
        cfg.save_instance(&inst1).unwrap();
        cfg.save_instance(&inst2).unwrap();

        let mc_ver_dir = cfg.versions_dir().join("1.21.4");
        let fabric_dir = cfg.versions_dir().join("fabric-1.21.4-0.16.10");
        fs::create_dir_all(&mc_ver_dir).unwrap();
        fs::create_dir_all(&fabric_dir).unwrap();
        fs::create_dir_all(cfg.natives_dir(&inst1.id)).unwrap();

        // Deleting inst1 should remove fabric loader dir & inst1 home/natives, but KEEP 1.21.4 because inst2 uses it
        cfg.delete_instance(&inst1.id).unwrap();
        assert!(!cfg.instance_dir(&inst1.id).exists());
        assert!(!cfg.natives_dir(&inst1.id).exists());
        assert!(!fabric_dir.exists());
        assert!(mc_ver_dir.exists());

        // Deleting inst2 should now remove 1.21.4 version dir too
        cfg.delete_instance(&inst2.id).unwrap();
        assert!(!cfg.instance_dir(&inst2.id).exists());
        assert!(!mc_ver_dir.exists());

        let _ = fs::remove_dir_all(&base);
    }
}
