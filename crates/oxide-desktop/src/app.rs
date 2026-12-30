use crate::auth::microsoft::{
    DeviceCodeInfo, poll_microsoft_login, refresh_microsoft, request_device_code,
};
use crate::auth::offline::create_offline_account;
use crate::auth::skins::{
    AccountTextures, cape_cache_path, cape_raw_cache_path, fetch_account_textures,
    head_cache_path, render_cape_preview_png, skin_cache_path, skin_model_cache_path,
};
use crate::auth::yggdrasil::{YggdrasilPreset, authenticate_yggdrasil, refresh_yggdrasil};
use crate::config::{LauncherConfig, move_data_directory, unique_instance_id};
use crate::discord::{DiscordRpcManager, PlayingInfo};
use crate::minecraft::download::download_file;
use crate::minecraft::java::detect_java_installations;
use crate::minecraft::launcher::prepare_and_launch;
use crate::minecraft::loaders::{fabric, forge};
use crate::minecraft::mojang::fetch_version_manifest;
use crate::minecraft::runtime::{
    delete_managed_runtime, install_runtime, scan_managed_runtimes,
};
use crate::models::{
    Account, AppEvent, ContentType, GithubRelease, InstalledMod, Instance, JavaInstallation,
    JavaVendor, LoaderType, ManagedRuntime, McVersionEntry, MediaFrame, MigrationReport,
    ModrinthCategory, ModrinthHit, ModrinthProjectDetail, ModrinthSort, ModrinthVersion,
    ReleaseAsset, TaskProgress,
};
use crate::mods::migrate::copy_and_update_instance;
use crate::mods::modrinth::{
    check_updates, fetch_icon_thumbnail, fetch_media_frames, get_project_detail,
    get_project_versions, install_fps_pack, install_mod_with_deps, install_specific_version,
    lookup_versions_by_hashes, search_mods,
};
use crate::mods::{delete_mod, scan_content_dir};
use crate::ui::accounts::{draw_accounts, draw_add_account_modal};
use crate::ui::instances::{draw_create_instance_modal, draw_instances};
use crate::ui::mods_view::draw_migrate_modal;
use crate::ui::runtimes::draw_runtimes;
use crate::ui::settings::{draw_data_dir_modal, draw_settings};
use crate::ui::sidebar::draw_sidebar;
use crate::ui::updates::draw_updates;
use crate::ui::{BORDER, CARD, DESTRUCTIVE, MUTED_FG, SUCCESS, apply_theme, win11_progress_bar};
use crate::updater::{
    current_version, download_update_installer, fetch_github_releases, is_newer_version,
};
use chrono::Utc;
use reqwest::Client;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::OnceLock;
use tokio::runtime::Runtime;
use tokio::sync::mpsc;

#[cfg(target_os = "windows")]
pub fn trim_working_set() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn SetProcessWorkingSetSize(
            hProcess: *mut core::ffi::c_void,
            dwMinimumWorkingSetSize: usize,
            dwMaximumWorkingSetSize: usize,
        ) -> i32;
    }
    unsafe {
        let proc = GetCurrentProcess();
        let _ = SetProcessWorkingSetSize(proc, usize::MAX, usize::MAX);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn trim_working_set() {}

#[cfg(target_os = "windows")]
fn find_launcher_hwnd() -> *mut core::ffi::c_void {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(
            lpClassName: *const u16,
            lpWindowName: *const u16,
        ) -> *mut core::ffi::c_void;
    }
    let title: Vec<u16> = "Oxide Launcher\0".encode_utf16().collect();
    unsafe { FindWindowW(core::ptr::null(), title.as_ptr()) }
}

#[cfg(target_os = "windows")]
fn minimize_launcher_window(egui_ctx: &egui::Context) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindow(hWnd: *mut core::ffi::c_void, nCmdShow: i32) -> i32;
    }
    let hwnd = find_launcher_hwnd();
    if !hwnd.is_null() {
        unsafe {
            let _ = ShowWindow(hwnd, 6); // SW_MINIMIZE
        }
    } else {
        egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        egui_ctx.request_repaint();
    }
}

#[cfg(target_os = "windows")]
fn restore_launcher_window(egui_ctx: &egui::Context) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindow(hWnd: *mut core::ffi::c_void, nCmdShow: i32) -> i32;
        fn SetForegroundWindow(hWnd: *mut core::ffi::c_void) -> i32;
    }
    let hwnd = find_launcher_hwnd();
    if !hwnd.is_null() {
        unsafe {
            let _ = ShowWindow(hwnd, 9); // SW_RESTORE
            let _ = SetForegroundWindow(hwnd);
        }
    }
    egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    egui_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    egui_ctx.request_repaint();
}

#[cfg(not(target_os = "windows"))]
fn minimize_launcher_window(egui_ctx: &egui::Context) {
    egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    egui_ctx.request_repaint();
}

#[cfg(not(target_os = "windows"))]
fn restore_launcher_window(egui_ctx: &egui::Context) {
    egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    egui_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    egui_ctx.request_repaint();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Instances,
    Runtimes,
    Accounts,
    Settings,
    Updates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceSubTab {
    Mods,
    ResourcePacks,
    ShaderPacks,
    Browse,
    Console,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModDetailTab {
    Overview,
    Versions,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameState {
    Idle,
    Launching { instance_id: String },
    Running { instance_id: String, pid: u32 },
}

#[derive(Debug, Clone)]
pub enum InstalledModStatus {
    NotInstalled,
    UpToDate,
    UpdateAvailable {
        installed: InstalledMod,
        latest: ModrinthVersion,
    },
}

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    DeleteInstance {
        id: String,
        name: String,
        mc_version: String,
    },
    RemoveAccount {
        id: String,
        username: String,
    },
    RemoveMod {
        instance_id: String,
        content_type: ContentType,
        mod_item: InstalledMod,
    },
    DeleteRuntime {
        label: String,
        dir: PathBuf,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountFormMode {
    Microsoft,
    Yggdrasil,
    Offline,
}

pub struct AccountFormState {
    pub open: bool,
    pub mode: AccountFormMode,
    pub preset: YggdrasilPreset,
    pub api_url: String,
    pub username: String,
    pub password: String,
    pub busy: bool,
    pub error: Option<String>,
    pub ms_device_code: Option<DeviceCodeInfo>,
}

impl Default for AccountFormState {
    fn default() -> Self {
        Self {
            open: false,
            mode: AccountFormMode::Microsoft,
            preset: YggdrasilPreset::ElyBy,
            api_url: YggdrasilPreset::ElyBy.default_url().to_string(),
            username: String::new(),
            password: String::new(),
            busy: false,
            error: None,
            ms_device_code: None,
        }
    }
}

#[derive(Default)]
pub struct CreateInstanceModal {
    pub open: bool,
    pub mc_version: String,
    pub version_filter: String,
    pub show_snapshots: bool,
    pub loader: LoaderType,
    pub loader_version: Option<String>,
    pub loading_versions: bool,
    pub error: Option<String>,
}

pub struct MigrateModal {
    pub open: bool,
    pub source_instance: Option<Instance>,
    pub target_mc_version: String,
    pub version_filter: String,
    pub target_loader: LoaderType,
    pub target_loader_version: Option<String>,
    pub loading_versions: bool,
    pub copy_options_txt: bool,
    pub running: bool,
    pub report: Option<MigrationReport>,
}

impl Default for MigrateModal {
    fn default() -> Self {
        Self {
            open: false,
            source_instance: None,
            target_mc_version: String::new(),
            version_filter: String::new(),
            target_loader: LoaderType::Fabric,
            target_loader_version: None,
            loading_versions: false,
            copy_options_txt: true,
            running: false,
            report: None,
        }
    }
}

#[derive(Default)]
pub struct DataDirModal {
    pub open: bool,
    pub target_path: Option<PathBuf>,
    pub moving: bool,
    pub error: Option<String>,
}

pub struct OxideApp {
    pub rt: Runtime,
    egui_ctx: egui::Context,
    client: OnceLock<Client>,
    pub tx: mpsc::UnboundedSender<AppEvent>,
    pub rx: mpsc::UnboundedReceiver<AppEvent>,
    pub config: LauncherConfig,
    pub active_tab: NavTab,
    pub instances: Vec<Instance>,
    pub selected_instance_id: Option<String>,
    pub instance_sub_tab: InstanceSubTab,
    pub mc_versions: Vec<McVersionEntry>,
    pub mc_versions_loading: bool,
    pub managed_runtimes: Vec<ManagedRuntime>,
    pub detected_java: Vec<JavaInstallation>,
    pub runtimes_loaded: bool,
    pub runtime_vendor_tab: JavaVendor,
    pub installing_runtime: bool,
    pub installed_mods: Vec<InstalledMod>,
    pub installed_resource_packs: Vec<InstalledMod>,
    pub installed_shader_packs: Vec<InstalledMod>,
    pub browse_content_type: ContentType,
    pub installing_keys: HashSet<String>,
    pub status_toast: Option<(String, f64)>,
    pub mod_search_query: String,
    pub mod_search_sort: ModrinthSort,
    pub mod_search_category: ModrinthCategory,
    pub mod_search_page: u32,
    pub mod_search_total: u64,
    pub mod_browse_loaded_for: Option<String>,
    pub mod_search_results: Vec<ModrinthHit>,
    pub mod_search_loading: bool,
    pub mod_icons: HashMap<String, Vec<u8>>,
    pub mod_icons_inflight: HashSet<String>,
    pub mod_media: HashMap<String, Option<Vec<MediaFrame>>>,
    pub mod_media_inflight: HashSet<String>,
    pub selected_mod_detail: Option<(ModrinthProjectDetail, Vec<ModrinthVersion>)>,
    pub mod_detail_history: Vec<(ModrinthProjectDetail, Vec<ModrinthVersion>)>,
    pub mod_detail_loading: bool,
    pub mod_detail_tab: ModDetailTab,
    pub account_form: AccountFormState,
    pub account_heads: HashMap<String, Vec<u8>>,
    pub account_capes: HashMap<String, Vec<u8>>,
    pub account_skins_raw: HashMap<String, Vec<u8>>,
    pub account_capes_raw: HashMap<String, Vec<u8>>,
    pub account_slim: HashMap<String, bool>,
    pub textures_inflight: HashSet<String>,
    pub skin_viewer: crate::ui::skin_viewer::SkinViewerState,
    pub create_modal: CreateInstanceModal,
    pub migrate_modal: MigrateModal,
    pub data_dir_modal: DataDirModal,
    pub confirm_action: Option<ConfirmAction>,
    pub releases: Vec<GithubRelease>,
    pub updates_loading: bool,
    pub updates_checked: bool,
    pub updates_error: Option<String>,
    pub update_available: Option<GithubRelease>,
    pub downloading_update: bool,
    pub progress: Option<TaskProgress>,
    pub status_error: Option<String>,
    pub game_state: GameState,
    pub game_logs: Vec<String>,
    pub discord_rpc: DiscordRpcManager,
    frame_count: u64,
    last_tab: NavTab,
    last_selected_instance: Option<String>,
    page_anim_start: Option<f64>,
}

impl OxideApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_theme(&cc.egui_ctx);

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(4)
            .thread_stack_size(2 * 1024 * 1024)
            .enable_all()
            .build()
            .expect("Failed to create Tokio runtime");

        let config = LauncherConfig::load();
        let _ = config.ensure_dirs();
        let instances = config.load_instances();
        let discord_rpc = DiscordRpcManager::new(
            config.discord_rpc,
            config.discord_client_id.clone(),
        );
        let (tx, rx) = mpsc::unbounded_channel();

        let skins_dir = config.skins_dir();
        let mut account_heads = HashMap::new();
        let mut account_capes = HashMap::new();
        let mut account_skins_raw = HashMap::new();
        let mut account_capes_raw = HashMap::new();
        let mut account_slim = HashMap::new();
        for acc in &config.accounts {
            if let Ok(bytes) = std::fs::read(head_cache_path(&skins_dir, &acc.id)) {
                account_heads.insert(acc.id.clone(), bytes);
            }
            if let Ok(bytes) = std::fs::read(cape_cache_path(&skins_dir, &acc.id)) {
                account_capes.insert(acc.id.clone(), bytes);
            }
            if let Ok(bytes) = std::fs::read(skin_cache_path(&skins_dir, &acc.id)) {
                account_skins_raw.insert(acc.id.clone(), bytes);
            }
            if let Ok(model) = std::fs::read_to_string(skin_model_cache_path(&skins_dir, &acc.id)) {
                account_slim.insert(acc.id.clone(), model.trim() == "slim");
            }
            if let Ok(bytes) = std::fs::read(cape_raw_cache_path(&skins_dir, &acc.id)) {
                account_capes_raw.insert(acc.id.clone(), bytes);
            } else if let Some(custom_cape) = &acc.custom_cape_path
                && let Ok(bytes) = std::fs::read(custom_cape)
            {
                account_capes_raw.insert(acc.id.clone(), bytes);
            }
        }

        let mut app = Self {
            rt,
            egui_ctx: cc.egui_ctx.clone(),
            client: OnceLock::new(),
            tx,
            rx,
            config,
            active_tab: NavTab::Instances,
            instances,
            selected_instance_id: None,
            instance_sub_tab: InstanceSubTab::Mods,
            mc_versions: Vec::new(),
            mc_versions_loading: false,
            managed_runtimes: Vec::new(),
            detected_java: Vec::new(),
            runtimes_loaded: false,
            runtime_vendor_tab: JavaVendor::Temurin,
            installing_runtime: false,
            installed_mods: Vec::new(),
            installed_resource_packs: Vec::new(),
            installed_shader_packs: Vec::new(),
            browse_content_type: ContentType::Mod,
            installing_keys: HashSet::new(),
            status_toast: None,
            mod_search_query: String::new(),
            mod_search_sort: ModrinthSort::Downloads,
            mod_search_category: ModrinthCategory::All,
            mod_search_page: 0,
            mod_search_total: 0,
            mod_browse_loaded_for: None,
            mod_search_results: Vec::new(),
            mod_search_loading: false,
            mod_icons: HashMap::new(),
            mod_icons_inflight: HashSet::new(),
            mod_media: HashMap::new(),
            mod_media_inflight: HashSet::new(),
            selected_mod_detail: None,
            mod_detail_history: Vec::new(),
            mod_detail_loading: false,
            mod_detail_tab: ModDetailTab::Overview,
            account_form: AccountFormState::default(),
            account_heads,
            account_capes,
            account_skins_raw,
            account_capes_raw,
            account_slim,
            textures_inflight: HashSet::new(),
            skin_viewer: crate::ui::skin_viewer::SkinViewerState::default(),
            create_modal: CreateInstanceModal::default(),
            migrate_modal: MigrateModal::default(),
            data_dir_modal: DataDirModal::default(),
            confirm_action: None,
            releases: Vec::new(),
            updates_loading: false,
            updates_checked: false,
            updates_error: None,
            update_available: None,
            downloading_update: false,
            progress: None,
            status_error: None,
            game_state: GameState::Idle,
            game_logs: Vec::new(),
            discord_rpc,
            frame_count: 0,
            last_tab: NavTab::Instances,
            last_selected_instance: None,
            page_anim_start: None,
        };
        app.check_for_updates();
        app.rt.spawn(async {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let _ = tokio::task::spawn_blocking(crate::updater::cleanup_temp_installers).await;
        });
        app
    }

    pub fn check_for_updates(&mut self) {
        if self.updates_loading {
            return;
        }
        self.updates_loading = true;
        self.updates_error = None;
        let client = self.http_client();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = fetch_github_releases(&client)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::ReleasesLoaded(res));
        });
    }

    pub fn download_and_launch_update(&mut self, asset: ReleaseAsset) {
        if self.downloading_update {
            return;
        }
        self.downloading_update = true;
        let client = self.http_client();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = download_update_installer(
                &client,
                &asset.browser_download_url,
                &asset.name,
                Some(&tx),
            )
            .await
            .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::UpdateInstallerReady(res));
        });
    }

    pub fn http_client(&self) -> Client {
        self.client
            .get_or_init(|| {
                Client::builder()
                    .user_agent(concat!("Oxide-Launcher/", env!("CARGO_PKG_VERSION")))
                    .pool_max_idle_per_host(4)
                    .build()
                    .expect("Failed to build HTTP client")
            })
            .clone()
    }

    pub fn load_mc_versions(&mut self) {
        if self.mc_versions_loading {
            return;
        }
        self.mc_versions_loading = true;
        let client = self.http_client();
        let config = self.config.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = fetch_version_manifest(&client, &config)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::McVersionsLoaded(res));
        });
    }

    pub fn refresh_runtimes(&mut self) {
        self.runtimes_loaded = true;
        let tx = self.tx.clone();
        let runtimes_dir = self.config.runtimes_dir();
        self.rt.spawn(async move {
            let (managed, system) = tokio::task::spawn_blocking(move || {
                (
                    scan_managed_runtimes(&runtimes_dir),
                    detect_java_installations(),
                )
            })
            .await
            .unwrap_or_default();
            let _ = tx.send(AppEvent::RuntimesLoaded { managed, system });
        });
    }

    pub fn install_runtime(&mut self, vendor: JavaVendor, major: u32) {
        self.installing_runtime = true;
        self.status_error = None;
        let client = self.http_client();
        let runtimes_dir = self.config.runtimes_dir();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = install_runtime(&client, &runtimes_dir, vendor, major, Some(&tx))
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::RuntimeInstalled(res));
        });
    }

    pub fn delete_runtime(&self, dir: PathBuf) {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = tokio::task::spawn_blocking(move || delete_managed_runtime(&dir))
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()))
                .map(|_| "ok".to_string());
            let _ = tx.send(AppEvent::RuntimeDeleted(res));
        });
    }

    pub fn select_instance(&mut self, id: &str) {
        self.selected_instance_id = Some(id.to_string());
        self.instance_sub_tab = InstanceSubTab::Mods;
        let is_vanilla = self
            .instances
            .iter()
            .find(|i| i.id == id)
            .is_some_and(|i| i.loader == LoaderType::Vanilla);
        self.browse_content_type = if is_vanilla {
            ContentType::ResourcePack
        } else {
            ContentType::Mod
        };
        self.mod_search_query.clear();
        self.mod_search_sort = ModrinthSort::Downloads;
        self.mod_search_category = ModrinthCategory::All;
        self.mod_search_results.clear();
        self.mod_browse_loaded_for = None;
        self.mod_search_page = 0;
        self.mod_search_total = 0;
        self.selected_mod_detail = None;
        self.scan_instance_content(id, ContentType::Mod);
        self.scan_instance_content(id, ContentType::ResourcePack);
        self.scan_instance_content(id, ContentType::ShaderPack);
    }

    pub fn delete_instance(&mut self, id: &str) {
        let _ = self.config.delete_instance(id);
        self.instances = self.config.load_instances();
        if self.selected_instance_id.as_deref() == Some(id) {
            self.selected_instance_id = None;
        }
    }

    pub fn remove_account(&mut self, id: &str) {
        self.config.accounts.retain(|a| a.id != id);
        self.account_heads.remove(id);
        self.account_capes.remove(id);
        self.account_skins_raw.remove(id);
        self.account_capes_raw.remove(id);
        self.account_slim.remove(id);
        self.textures_inflight.remove(id);
        if self.skin_viewer.preview_account_id.as_deref() == Some(id) {
            self.skin_viewer.preview_account_id = None;
            self.skin_viewer.invalidate_textures();
        }
        if self.config.active_account_id.as_deref() == Some(id) {
            self.config.active_account_id = self.config.accounts.first().map(|a| a.id.clone());
        }
        let _ = self.config.save();
    }

    pub fn execute_confirm_action(&mut self) {
        let Some(action) = self.confirm_action.take() else {
            return;
        };
        match action {
            ConfirmAction::DeleteInstance { id, .. } => {
                self.delete_instance(&id);
            }
            ConfirmAction::RemoveAccount { id, .. } => {
                self.remove_account(&id);
            }
            ConfirmAction::RemoveMod {
                instance_id,
                content_type,
                mod_item,
            } => {
                if let Err(e) = delete_mod(&mod_item) {
                    self.status_error = Some(e.to_string());
                } else {
                    self.scan_instance_content(&instance_id, content_type);
                }
            }
            ConfirmAction::DeleteRuntime { dir, .. } => {
                self.delete_runtime(dir);
            }
        }
    }

    pub fn installed_list(&self, kind: ContentType) -> &[InstalledMod] {
        match kind {
            ContentType::Mod => &self.installed_mods,
            ContentType::ResourcePack => &self.installed_resource_packs,
            ContentType::ShaderPack => &self.installed_shader_packs,
        }
    }

    pub fn installed_status_for_project(
        &self,
        kind: ContentType,
        project_id: &str,
    ) -> InstalledModStatus {
        let Some(installed) = self
            .installed_list(kind)
            .iter()
            .find(|m| m.project_id.as_deref() == Some(project_id))
            .cloned()
        else {
            return InstalledModStatus::NotInstalled;
        };

        if let Some(latest) = installed.update_available.clone() {
            InstalledModStatus::UpdateAvailable { installed, latest }
        } else {
            InstalledModStatus::UpToDate
        }
    }

    pub fn installed_status_for_detail(
        &self,
        kind: ContentType,
        project_id: &str,
        versions: &[ModrinthVersion],
    ) -> InstalledModStatus {
        let list = self.installed_list(kind);
        if let Some(installed) = list
            .iter()
            .find(|m| m.project_id.as_deref() == Some(project_id))
            .cloned()
        {
            if let Some(latest) = installed.update_available.clone() {
                return InstalledModStatus::UpdateAvailable { installed, latest };
            }
            if let Some(latest) = versions.first()
                && installed.installed_version_id.as_deref() != Some(latest.id.as_str())
                && latest
                    .primary_file()
                    .is_some_and(|f| !f.hashes.sha1.eq_ignore_ascii_case(&installed.sha1))
            {
                return InstalledModStatus::UpdateAvailable {
                    installed,
                    latest: latest.clone(),
                };
            }
            return InstalledModStatus::UpToDate;
        }

        // Fallback: direct SHA-1 match against fetched project versions
        for v in versions {
            if let Some(installed) = list.iter().find(|m| {
                v.files
                    .iter()
                    .any(|f| f.hashes.sha1.eq_ignore_ascii_case(&m.sha1))
            }) {
                let installed = installed.clone();
                if let Some(latest) = versions.first()
                    && latest.id != v.id
                    && latest
                        .primary_file()
                        .is_some_and(|f| !f.hashes.sha1.eq_ignore_ascii_case(&installed.sha1))
                {
                    return InstalledModStatus::UpdateAvailable {
                        installed,
                        latest: latest.clone(),
                    };
                }
                return InstalledModStatus::UpToDate;
            }
        }

        InstalledModStatus::NotInstalled
    }

    pub fn resolve_installed_modrinth_status(&self, instance: &Instance, kind: ContentType) {
        let hashes: Vec<String> = self
            .installed_list(kind)
            .iter()
            .filter(|m| !m.sha1.is_empty())
            .map(|m| m.sha1.clone())
            .collect();
        if hashes.is_empty() {
            return;
        }
        let client = self.http_client();
        let mc_ver = instance.mc_version.clone();
        let loader = instance.loader;
        let id = instance.id.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let (installed_res, latest_res) = futures_util::join!(
                lookup_versions_by_hashes(&client, &hashes),
                check_updates(&client, kind, &hashes, &mc_ver, loader)
            );
            let installed_versions = installed_res.unwrap_or_default();
            let latest_versions = latest_res.unwrap_or_default();
            if !installed_versions.is_empty() || !latest_versions.is_empty() {
                let _ = tx.send(AppEvent::InstalledModrinthResolved {
                    instance_id: id,
                    content_type: kind,
                    installed_versions,
                    latest_versions,
                });
            }
        });
    }

    pub fn scan_instance_content(&self, instance_id: &str, kind: ContentType) {
        let dir = self.config.instance_content_dir(instance_id, kind);
        let id = instance_id.to_string();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let mods = tokio::task::spawn_blocking(move || scan_content_dir(&dir, kind))
                .await
                .unwrap_or_default();
            let _ = tx.send(AppEvent::ModsScanned {
                instance_id: id,
                content_type: kind,
                mods,
            });
        });
    }

    pub fn check_instance_content_updates(&mut self, instance: &Instance, kind: ContentType) {
        let hashes: Vec<String> = self
            .installed_list(kind)
            .iter()
            .filter(|m| !m.sha1.is_empty())
            .map(|m| m.sha1.clone())
            .collect();
        if hashes.is_empty() {
            return;
        }
        self.progress = Some(TaskProgress {
            label: format!("Checking {} updates...", kind.label()),
            current: 0,
            total: 0,
            done: false,
        });
        let client = self.http_client();
        let mc_ver = instance.mc_version.clone();
        let loader = instance.loader;
        let id = instance.id.clone();
        let tx = self.tx.clone();

        self.rt.spawn(async move {
            let res = check_updates(&client, kind, &hashes, &mc_ver, loader).await;
            let _ = tx.send(AppEvent::Progress(TaskProgress {
                label: "Update check done".into(),
                current: 1,
                total: 1,
                done: true,
            }));
            match res {
                Ok(updates) => {
                    let _ = tx.send(AppEvent::ModUpdatesChecked {
                        instance_id: id,
                        content_type: kind,
                        updates,
                        error: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::ModUpdatesChecked {
                        instance_id: id,
                        content_type: kind,
                        updates: Default::default(),
                        error: Some(e.to_string()),
                    });
                }
            }
        });
    }

    pub fn update_single_content(
        &mut self,
        instance: &Instance,
        kind: ContentType,
        old_mod: InstalledMod,
        new_ver: ModrinthVersion,
    ) {
        self.progress = Some(TaskProgress {
            label: format!("Updating {}...", old_mod.name),
            current: 0,
            total: 0,
            done: false,
        });
        let client = self.http_client();
        let dir = self.config.instance_content_dir(&instance.id, kind);
        let id = instance.id.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Some(file) = new_ver.primary_file() {
                let dest = dir.join(&file.filename);
                let res = download_file(&client, &file.url, &dest, Some(&file.hashes.sha1)).await;
                let _ = tx.send(AppEvent::Progress(TaskProgress {
                    label: "Updated".into(),
                    current: 1,
                    total: 1,
                    done: true,
                }));
                match res {
                    Ok(()) => {
                        if old_mod.path != dest {
                            let _ = std::fs::remove_file(&old_mod.path);
                        }
                        let _ = tx.send(AppEvent::ModInstalled {
                            instance_id: id,
                            content_type: kind,
                            project_key: None,
                            result: Ok(vec![file.filename.clone()]),
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(AppEvent::StatusError(e.to_string()));
                    }
                }
            }
        });
    }

    pub fn update_all_content(&mut self, instance: &Instance, kind: ContentType) {
        let updatable: Vec<(InstalledMod, ModrinthVersion)> = self
            .installed_list(kind)
            .iter()
            .filter_map(|m| m.update_available.clone().map(|u| (m.clone(), u)))
            .collect();
        if updatable.is_empty() {
            return;
        }
        let total = updatable.len() as u64;
        self.progress = Some(TaskProgress {
            label: format!("Updating {} {}...", total, kind.label()),
            current: 0,
            total,
            done: false,
        });
        let client = self.http_client();
        let dir = self.config.instance_content_dir(&instance.id, kind);
        let id = instance.id.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let mut updated_names = Vec::new();
            for (idx, (old_mod, new_ver)) in updatable.into_iter().enumerate() {
                if let Some(file) = new_ver.primary_file() {
                    let dest = dir.join(&file.filename);
                    if download_file(&client, &file.url, &dest, Some(&file.hashes.sha1))
                        .await
                        .is_ok()
                    {
                        if old_mod.path != dest {
                            let _ = std::fs::remove_file(&old_mod.path);
                        }
                        updated_names.push(file.filename.clone());
                    }
                }
                let _ = tx.send(AppEvent::Progress(TaskProgress {
                    label: format!("Updating {} ({}/{})...", kind.label(), idx + 1, total),
                    current: (idx + 1) as u64,
                    total,
                    done: false,
                }));
            }
            let _ = tx.send(AppEvent::Progress(TaskProgress {
                label: "Updates complete".into(),
                current: total,
                total,
                done: true,
            }));
            let _ = tx.send(AppEvent::ModInstalled {
                instance_id: id,
                content_type: kind,
                project_key: None,
                result: Ok(updated_names),
            });
        });
    }

    pub fn search_modrinth(&mut self, instance: &Instance) {
        let kind = self.browse_content_type;
        if kind == ContentType::Mod && instance.loader == LoaderType::Vanilla {
            return;
        }
        self.mod_search_loading = true;
        self.mod_browse_loaded_for = Some(format!("{}:{:?}", instance.id, kind));
        let client = self.http_client();
        let query = self.mod_search_query.clone();
        let mc_ver = instance.mc_version.clone();
        let loader = instance.loader;
        let sort = self.mod_search_sort;
        let category = self.mod_search_category;
        let offset = self.mod_search_page * 20;
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = search_mods(
                &client,
                kind,
                &query,
                &mc_ver,
                loader,
                sort,
                category,
                offset,
                20,
            )
            .await
            .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::ModSearchResults(res));
        });
    }

    pub fn open_mod_detail(&mut self, instance: &Instance, project_id: String) {
        self.clear_mod_media();
        let kind = self.browse_content_type;
        self.mod_detail_loading = true;
        self.selected_mod_detail = None;
        self.mod_detail_tab = ModDetailTab::Overview;
        let client = self.http_client();
        let mc_ver = instance.mc_version.clone();
        let loader = instance.loader;
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = async {
                let (detail, versions) = futures_util::try_join!(
                    get_project_detail(&client, &project_id),
                    get_project_versions(&client, kind, &project_id, &mc_ver, loader)
                )?;
                Ok::<_, anyhow::Error>((detail, versions))
            }
            .await
            .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::ModDetailLoaded(res));
        });
    }

    pub fn install_modrinth_version(
        &mut self,
        instance: &Instance,
        kind: ContentType,
        version: ModrinthVersion,
    ) {
        let key = version.id.clone();
        self.installing_keys.insert(key.clone());
        self.progress = Some(TaskProgress {
            label: format!("Installing {}...", version.version_number),
            current: 0,
            total: 0,
            done: false,
        });
        let client = self.http_client();
        let mc_ver = instance.mc_version.clone();
        let loader = instance.loader;
        let dir = self.config.instance_content_dir(&instance.id, kind);
        let id = instance.id.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = install_specific_version(
                &client,
                kind,
                &version,
                &mc_ver,
                loader,
                &dir,
                Some(&tx),
            )
            .await
            .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::ModInstalled {
                instance_id: id,
                content_type: kind,
                project_key: Some(key),
                result: res,
            });
        });
    }

    pub fn queue_mod_icons(&mut self, hits: &[ModrinthHit]) {
        for hit in hits {
            if self.mod_icons.contains_key(&hit.project_id)
                || self.mod_icons_inflight.contains(&hit.project_id)
            {
                continue;
            }
            let Some(url) = hit.icon_url.as_ref().filter(|u| !u.is_empty()).cloned() else {
                continue;
            };
            self.mod_icons_inflight.insert(hit.project_id.clone());
            let pid = hit.project_id.clone();
            let client = self.http_client();
            let tx = self.tx.clone();
            self.rt.spawn(async move {
                if let Ok(png_bytes) = fetch_icon_thumbnail(&client, &url).await {
                    let _ = tx.send(AppEvent::ModIconLoaded {
                        project_id: pid,
                        png_bytes,
                    });
                }
            });
        }
    }

    pub fn request_mod_media(&mut self, url: String) {
        if self.mod_media.contains_key(&url) || self.mod_media_inflight.contains(&url) {
            return;
        }
        if self.mod_media.len() >= 16 {
            self.clear_mod_media();
        }
        self.mod_media_inflight.insert(url.clone());
        let client = self.http_client();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = fetch_media_frames(&client, &url)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::ModMediaLoaded { url, result: res });
        });
    }

    pub fn clear_mod_media(&mut self) {
        if self.mod_media.is_empty() && self.mod_media_inflight.is_empty() {
            return;
        }
        let urls: Vec<String> = self.mod_media.keys().cloned().collect();
        self.egui_ctx.data_mut(|d| {
            for url in urls {
                d.remove::<(egui::TextureHandle, usize)>(egui::Id::new(("mod_media_tex", url)));
            }
        });
        self.mod_media.clear();
        self.mod_media_inflight.clear();
        trim_working_set();
    }

    pub fn install_modrinth_mod(&mut self, instance: &Instance, kind: ContentType, project_id: String) {
        let key = project_id.clone();
        self.installing_keys.insert(key.clone());
        self.progress = Some(TaskProgress {
            label: format!("Installing {}...", kind.singular()),
            current: 0,
            total: 0,
            done: false,
        });
        let client = self.http_client();
        let mc_ver = instance.mc_version.clone();
        let loader = instance.loader;
        let dir = self.config.instance_content_dir(&instance.id, kind);
        let id = instance.id.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = install_mod_with_deps(
                &client,
                kind,
                &project_id,
                &mc_ver,
                loader,
                &dir,
                Some(&tx),
            )
            .await
            .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::ModInstalled {
                instance_id: id,
                content_type: kind,
                project_key: Some(key),
                result: res,
            });
        });
    }

    pub fn install_fps_pack_for_instance(&mut self, instance: &Instance) {
        self.installing_keys.insert("fps_pack".into());
        self.progress = Some(TaskProgress {
            label: "Installing FPS Pack...".into(),
            current: 0,
            total: 0,
            done: false,
        });
        let client = self.http_client();
        let mc_ver = instance.mc_version.clone();
        let loader = instance.loader;
        let mods_dir = self.config.instance_mods_dir(&instance.id);
        let id = instance.id.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = install_fps_pack(&client, &mc_ver, loader, &mods_dir, Some(&tx))
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::ModInstalled {
                instance_id: id,
                content_type: ContentType::Mod,
                project_key: Some("fps_pack".into()),
                result: res,
            });
        });
    }

    pub fn open_create_modal(&mut self) {
        if self.mc_versions.is_empty() {
            self.load_mc_versions();
        }
        let default_mc = self
            .mc_versions
            .iter()
            .find(|v| v.kind == "release")
            .map(|v| v.id.clone())
            .unwrap_or_else(|| "1.21.4".into());
        self.create_modal = CreateInstanceModal {
            open: true,
            mc_version: default_mc,
            loader: LoaderType::Fabric,
            ..Default::default()
        };
        self.fetch_loader_versions_for_create();
    }

    pub fn fetch_loader_versions_for_create(&mut self) {
        let loader = self.create_modal.loader;
        let mc_ver = self.create_modal.mc_version.clone();
        self.create_modal.loader_version = None;
        self.create_modal.error = None;
        if loader == LoaderType::Vanilla || mc_ver.is_empty() {
            self.create_modal.loading_versions = false;
            return;
        }
        self.create_modal.loading_versions = true;
        self.fetch_loader_versions(loader, mc_ver);
    }

    pub fn fetch_loader_versions_for_migrate(&mut self) {
        let loader = self.migrate_modal.target_loader;
        let mc_ver = self.migrate_modal.target_mc_version.clone();
        self.migrate_modal.target_loader_version = None;
        if loader == LoaderType::Vanilla || mc_ver.is_empty() {
            self.migrate_modal.loading_versions = false;
            return;
        }
        self.migrate_modal.loading_versions = true;
        self.fetch_loader_versions(loader, mc_ver);
    }

    fn fetch_loader_versions(&self, loader: LoaderType, mc_ver: String) {
        let client = self.http_client();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = match loader {
                LoaderType::Fabric | LoaderType::Quilt => {
                    fabric::fetch_versions(&client, loader, &mc_ver).await
                }
                LoaderType::Forge | LoaderType::NeoForge => {
                    forge::fetch_versions(&client, loader, &mc_ver).await
                }
                LoaderType::Vanilla => Ok(vec![]),
            }
            .map_err(|e| e.to_string());

            let _ = tx.send(AppEvent::LoaderVersionsLoaded {
                loader,
                mc_version: mc_ver,
                result: res,
            });
        });
    }

    pub fn submit_create_instance(&mut self) {
        let name = format!(
            "{} {}",
            self.create_modal.mc_version,
            self.create_modal.loader.display_name()
        );
        let inst = Instance {
            id: unique_instance_id(&self.config.instances_dir(), &name),
            name,
            mc_version: self.create_modal.mc_version.clone(),
            loader: self.create_modal.loader,
            loader_version: self.create_modal.loader_version.clone(),
            java_path: None,
            ram_mb: None,
            created_at: Utc::now().to_rfc3339(),
        };
        match self.config.save_instance(&inst) {
            Ok(()) => {
                self.instances = self.config.load_instances();
                self.create_modal.open = false;
                self.select_instance(&inst.id);
            }
            Err(e) => {
                self.create_modal.error = Some(e.to_string());
            }
        }
    }

    pub fn open_migrate_modal(&mut self, source: &Instance) {
        if self.mc_versions.is_empty() {
            self.load_mc_versions();
        }
        let target_mc = self
            .mc_versions
            .iter()
            .find(|v| v.kind == "release")
            .map(|v| v.id.clone())
            .unwrap_or_else(|| source.mc_version.clone());
        let target_loader = if source.loader == LoaderType::Vanilla {
            LoaderType::Fabric
        } else {
            source.loader
        };
        self.migrate_modal = MigrateModal {
            open: true,
            source_instance: Some(source.clone()),
            target_mc_version: target_mc,
            version_filter: String::new(),
            target_loader,
            target_loader_version: None,
            loading_versions: false,
            copy_options_txt: true,
            running: false,
            report: None,
        };
        self.fetch_loader_versions_for_migrate();
    }

    pub fn start_migration(&mut self) {
        let Some(source) = self.migrate_modal.source_instance.clone() else {
            return;
        };
        self.migrate_modal.running = true;
        let config = self.config.clone();
        let client = self.http_client();
        let target_mc = self.migrate_modal.target_mc_version.clone();
        let target_loader = self.migrate_modal.target_loader;
        let new_name = format!("{} {}", target_mc, target_loader.display_name());
        let target_lv = self.migrate_modal.target_loader_version.clone();
        let copy_opts = self.migrate_modal.copy_options_txt;
        let tx = self.tx.clone();

        self.rt.spawn(async move {
            let res = copy_and_update_instance(
                &config,
                &client,
                &source,
                new_name,
                target_mc,
                target_loader,
                target_lv,
                copy_opts,
                Some(&tx),
            )
            .await
            .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::MigrationCompleted(res));
        });
    }

    pub fn submit_offline_login(&mut self) {
        let acc = create_offline_account(&self.account_form.username);
        self.account_form.username.clear();
        self.account_form.error = None;
        self.account_form.open = false;
        self.add_or_replace_account(acc);
    }

    pub fn submit_yggdrasil_login(&mut self) {
        self.account_form.busy = true;
        self.account_form.error = None;
        let client = self.http_client();
        let api_url = self.account_form.api_url.clone();
        let username = self.account_form.username.clone();
        let password = self.account_form.password.clone();
        let tx = self.tx.clone();

        self.rt.spawn(async move {
            let res = authenticate_yggdrasil(&client, &api_url, &username, &password)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::AccountAdded(res));
        });
    }

    pub fn refresh_yggdrasil_account(&self, account: Account) {
        let client = self.http_client();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = refresh_yggdrasil(&client, &account)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::AccountRefreshed(res));
        });
    }

    pub fn start_microsoft_login(&mut self) {
        self.account_form.busy = true;
        self.account_form.error = None;
        self.account_form.ms_device_code = None;
        let client = self.http_client();
        let tx = self.tx.clone();

        self.rt.spawn(async move {
            match request_device_code(&client).await {
                Ok(info) => {
                    let _ = tx.send(AppEvent::MicrosoftDeviceCode(Ok(info.clone())));
                    let res = poll_microsoft_login(&client, &info)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(AppEvent::AccountAdded(res));
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::MicrosoftDeviceCode(Err(e.to_string())));
                }
            }
        });
    }

    pub fn refresh_microsoft_account(&self, account: Account) {
        let client = self.http_client();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = refresh_microsoft(&client, &account)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::AccountRefreshed(res));
        });
    }

    pub fn fetch_account_textures_async(&mut self, account: Account) {
        if !self.textures_inflight.insert(account.id.clone()) {
            return;
        }
        let client = self.http_client();
        let skins_dir = self.config.skins_dir();
        let tx = self.tx.clone();
        let acc_id = account.id.clone();
        self.rt.spawn(async move {
            let tex = fetch_account_textures(&client, &account, &skins_dir)
                .await
                .unwrap_or_else(|_| AccountTextures::default());
            let _ = tx.send(AppEvent::AccountTexturesLoaded {
                account_id: acc_id,
                head_png: tex.head_png,
                cape_png: tex.cape_png,
                skin_raw_png: tex.skin_raw_png,
                cape_raw_png: tex.cape_raw_png,
                is_slim: tex.is_slim,
            });
        });
    }

    pub fn set_account_custom_cape(&mut self, account_id: &str, cape_path: Option<PathBuf>) {
        if let Some(acc) = self.config.accounts.iter_mut().find(|a| a.id == account_id) {
            acc.custom_cape_path = cape_path.clone();
            let acc_clone = acc.clone();
            let _ = self.config.save();

            if let Some(path) = cape_path {
                if let Ok(bytes) = std::fs::read(&path) {
                    let raw_cache = cape_raw_cache_path(&self.config.skins_dir(), account_id);
                    let _ = std::fs::write(raw_cache, &bytes);
                    self.account_capes_raw
                        .insert(account_id.to_string(), bytes.clone());
                    if let Ok(preview) = render_cape_preview_png(&bytes) {
                        let cache = cape_cache_path(&self.config.skins_dir(), account_id);
                        let _ = std::fs::write(cache, &preview);
                        self.account_capes.insert(account_id.to_string(), preview);
                    }
                    self.skin_viewer.preview_account_id = Some(account_id.to_string());
                    self.skin_viewer.invalidate_textures();
                }
            } else {
                let cache = cape_cache_path(&self.config.skins_dir(), account_id);
                let raw_cache = cape_raw_cache_path(&self.config.skins_dir(), account_id);
                let _ = std::fs::remove_file(cache);
                let _ = std::fs::remove_file(raw_cache);
                self.account_capes.remove(account_id);
                self.account_capes_raw.remove(account_id);
                self.skin_viewer.invalidate_textures();
                self.fetch_account_textures_async(acc_clone);
            }
        }
    }

    fn add_or_replace_account(&mut self, account: Account) {
        let acc_clone = account.clone();
        self.config.active_account_id = Some(account.id.clone());
        self.config.accounts.push(account);
        let _ = self.config.save();
        self.fetch_account_textures_async(acc_clone);
    }

    pub fn launch_instance(&mut self, instance: &Instance) {
        if !matches!(self.game_state, GameState::Idle) {
            return;
        }
        let Some(account) = self.config.active_account().cloned() else {
            self.status_error = Some("Add or select an account first in Accounts.".into());
            self.active_tab = NavTab::Accounts;
            return;
        };

        self.status_error = None;
        self.game_logs.clear();
        self.game_state = GameState::Launching {
            instance_id: instance.id.clone(),
        };
        self.instance_sub_tab = InstanceSubTab::Console;

        let client = self.http_client();
        let config = self.config.clone();
        let inst = instance.clone();
        let tx = self.tx.clone();
        let egui_ctx = self.egui_ctx.clone();
        let hide_on_launch = self.config.hide_on_launch;
        let rpc = self.discord_rpc.handle();

        self.rt.spawn(async move {
            match prepare_and_launch(&client, &config, &inst, &account, tx.clone()).await {
                Ok(mut child) => {
                    let pid = child.id();
                    rpc.set_playing(PlayingInfo {
                        instance_name: inst.name.clone(),
                        mc_version: inst.mc_version.clone(),
                        loader: inst.loader,
                        loader_version: inst.loader_version.clone(),
                        started_at: Utc::now().timestamp(),
                    });
                    let _ = tx.send(AppEvent::LaunchStarted {
                        instance_id: inst.id.clone(),
                        name: inst.name.clone(),
                        pid,
                    });
                    egui_ctx.request_repaint();
                    if hide_on_launch {
                        minimize_launcher_window(&egui_ctx);
                    }
                    let status = tokio::task::spawn_blocking(move || child.wait()).await;
                    let code = status.ok().and_then(|r| r.ok()).and_then(|s| s.code());
                    rpc.set_idle();
                    let _ = tx.send(AppEvent::GameExited(code));
                    egui_ctx.request_repaint();
                    if hide_on_launch {
                        restore_launcher_window(&egui_ctx);
                    }
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::LaunchFailed(e.to_string()));
                    egui_ctx.request_repaint();
                    if hide_on_launch {
                        restore_launcher_window(&egui_ctx);
                    }
                }
            }
        });
    }

    pub fn kill_running_game(&mut self) {
        if let GameState::Running { pid, .. } = self.game_state {
            self.game_logs
                .push(format!("[Oxide] Killing Minecraft (PID {})...", pid));
            self.rt.spawn_blocking(move || {
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    let _ = std::process::Command::new("taskkill")
                        .args(["/PID", &pid.to_string(), "/T", "/F"])
                        .creation_flags(0x08000000)
                        .status();
                }
                #[cfg(not(target_os = "windows"))]
                {
                    let _ = std::process::Command::new("kill")
                        .args(["-9", &pid.to_string()])
                        .status();
                }
            });
        }
    }

    pub fn prompt_change_data_dir(&mut self, new_path: PathBuf) {
        if new_path == self.config.data_dir {
            return;
        }
        self.data_dir_modal = DataDirModal {
            open: true,
            target_path: Some(new_path),
            moving: false,
            error: None,
        };
    }

    pub fn apply_data_dir_switch_only(&mut self) {
        let Some(new_path) = self.data_dir_modal.target_path.clone() else {
            return;
        };
        self.config.data_dir = new_path;
        let _ = self.config.ensure_dirs();
        let _ = self.config.save();
        self.instances = self.config.load_instances();
        self.selected_instance_id = None;
        self.refresh_runtimes();
        self.data_dir_modal = DataDirModal::default();
    }

    pub fn apply_data_dir_move(&mut self) {
        let Some(new_path) = self.data_dir_modal.target_path.clone() else {
            return;
        };
        let old_path = self.config.data_dir.clone();
        self.data_dir_modal.moving = true;
        self.data_dir_modal.error = None;
        let tx = self.tx.clone();
        let tx_done = self.tx.clone();

        self.rt.spawn(async move {
            let new_clone = new_path.clone();
            let res = tokio::task::spawn_blocking(move || {
                move_data_directory(&old_path, &new_clone, Some(&tx))
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| e.to_string()))
            .map(|_| new_path);

            let _ = tx_done.send(AppEvent::DataDirChanged(res));
        });
    }

    fn drain_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AppEvent::Progress(p) => {
                    if p.done {
                        self.progress = None;
                    } else {
                        self.progress = Some(p);
                    }
                }
                AppEvent::McVersionsLoaded(Ok(list)) => {
                    self.mc_versions_loading = false;
                    self.mc_versions = list;
                    if self.create_modal.open
                        && self.create_modal.loader_version.is_none()
                        && let Some(latest) = self.mc_versions.iter().find(|v| v.kind == "release")
                    {
                        self.create_modal.mc_version = latest.id.clone();
                        self.fetch_loader_versions_for_create();
                    }
                    if self.migrate_modal.open
                        && self.migrate_modal.target_loader_version.is_none()
                        && let Some(latest) = self.mc_versions.iter().find(|v| v.kind == "release")
                    {
                        self.migrate_modal.target_mc_version = latest.id.clone();
                        self.fetch_loader_versions_for_migrate();
                    }
                }
                AppEvent::McVersionsLoaded(Err(e)) => {
                    self.mc_versions_loading = false;
                    self.status_error = Some(e);
                }
                AppEvent::LoaderVersionsLoaded {
                    loader,
                    mc_version,
                    result,
                } => {
                    if self.create_modal.open
                        && self.create_modal.loader == loader
                        && self.create_modal.mc_version == mc_version
                    {
                        self.create_modal.loading_versions = false;
                        match result {
                            Ok(vers) => {
                                self.create_modal.loader_version = vers.first().cloned();
                                if self.create_modal.loader_version.is_none() {
                                    self.create_modal.error = Some(format!(
                                        "No {} build for {}",
                                        loader.display_name(),
                                        mc_version
                                    ));
                                }
                            }
                            Err(e) => {
                                self.create_modal.error = Some(e);
                            }
                        }
                    } else if self.migrate_modal.open
                        && self.migrate_modal.target_loader == loader
                        && self.migrate_modal.target_mc_version == mc_version
                    {
                        self.migrate_modal.loading_versions = false;
                        if let Ok(vers) = result {
                            self.migrate_modal.target_loader_version = vers.first().cloned();
                        }
                    }
                }
                AppEvent::MicrosoftDeviceCode(res) => match res {
                    Ok(info) => {
                        self.account_form.ms_device_code = Some(info);
                    }
                    Err(e) => {
                        self.account_form.busy = false;
                        self.account_form.ms_device_code = None;
                        self.account_form.error = Some(e);
                    }
                },
                AppEvent::AccountAdded(res) => {
                    self.account_form.busy = false;
                    self.account_form.ms_device_code = None;
                    match res {
                        Ok(acc) => {
                            self.account_form.password.clear();
                            self.account_form.error = None;
                            self.account_form.open = false;
                            self.add_or_replace_account(acc);
                        }
                        Err(e) => {
                            self.account_form.error = Some(e);
                        }
                    }
                }
                AppEvent::AccountRefreshed(res) => match res {
                    Ok(updated) => {
                        let upd_clone = updated.clone();
                        if let Some(slot) = self
                            .config
                            .accounts
                            .iter_mut()
                            .find(|a| a.id == updated.id)
                        {
                            *slot = updated;
                        }
                        let _ = self.config.save();
                        self.fetch_account_textures_async(upd_clone);
                    }
                    Err(e) => {
                        self.status_error = Some(e);
                    }
                },
                AppEvent::AccountTexturesLoaded {
                    account_id,
                    head_png,
                    cape_png,
                    skin_raw_png,
                    cape_raw_png,
                    is_slim,
                } => {
                    self.textures_inflight.remove(&account_id);
                    if let Some(h) = head_png {
                        self.account_heads.insert(account_id.clone(), h);
                    }
                    if let Some(c) = cape_png {
                        self.account_capes.insert(account_id.clone(), c);
                    }
                    if let Some(s) = skin_raw_png {
                        self.account_skins_raw.insert(account_id.clone(), s);
                    }
                    if let Some(cr) = cape_raw_png {
                        self.account_capes_raw.insert(account_id.clone(), cr);
                    }
                    self.account_slim.insert(account_id, is_slim);
                    self.skin_viewer.invalidate_textures();
                }
                AppEvent::ModsScanned {
                    instance_id,
                    content_type,
                    mods,
                } => {
                    if self.selected_instance_id.as_deref() == Some(instance_id.as_str()) {
                        let has_items = !mods.is_empty();
                        match content_type {
                            ContentType::Mod => self.installed_mods = mods,
                            ContentType::ResourcePack => self.installed_resource_packs = mods,
                            ContentType::ShaderPack => self.installed_shader_packs = mods,
                        }
                        if has_items
                            && let Some(inst) = self
                                .instances
                                .iter()
                                .find(|i| i.id == instance_id)
                                .cloned()
                        {
                            self.resolve_installed_modrinth_status(&inst, content_type);
                        }
                    }
                }
                AppEvent::InstalledModrinthResolved {
                    instance_id,
                    content_type,
                    installed_versions,
                    latest_versions,
                } => {
                    if self.selected_instance_id.as_deref() == Some(instance_id.as_str()) {
                        let list = match content_type {
                            ContentType::Mod => &mut self.installed_mods,
                            ContentType::ResourcePack => &mut self.installed_resource_packs,
                            ContentType::ShaderPack => &mut self.installed_shader_packs,
                        };
                        for m in list {
                            if let Some(inst_ver) = installed_versions.get(&m.sha1) {
                                m.project_id = Some(inst_ver.project_id.clone());
                                m.installed_version_id = Some(inst_ver.id.clone());
                            }
                            if let Some(upd) = latest_versions.get(&m.sha1) {
                                if m.project_id.is_none() {
                                    m.project_id = Some(upd.project_id.clone());
                                }
                                let is_newer = upd
                                    .primary_file()
                                    .is_some_and(|f| !f.hashes.sha1.eq_ignore_ascii_case(&m.sha1))
                                    && m.installed_version_id.as_deref() != Some(upd.id.as_str());
                                m.update_available = if is_newer { Some(upd.clone()) } else { None };
                            }
                        }
                    }
                }
                AppEvent::ModUpdatesChecked {
                    instance_id,
                    content_type,
                    updates,
                    error,
                } => {
                    if let Some(err) = error {
                        self.status_error = Some(err);
                    } else if self.selected_instance_id.as_deref() == Some(instance_id.as_str()) {
                        let list = match content_type {
                            ContentType::Mod => &mut self.installed_mods,
                            ContentType::ResourcePack => &mut self.installed_resource_packs,
                            ContentType::ShaderPack => &mut self.installed_shader_packs,
                        };
                        let mut count = 0usize;
                        for m in list {
                            if let Some(upd) = updates.get(&m.sha1)
                                && upd
                                    .primary_file()
                                    .is_some_and(|f| !f.hashes.sha1.eq_ignore_ascii_case(&m.sha1))
                            {
                                m.update_available = Some(upd.clone());
                                count += 1;
                            } else {
                                m.update_available = None;
                            }
                        }
                        let now = self.egui_ctx.input(|i| i.time);
                        let msg = if count == 0 {
                            format!("All {} are up to date", content_type.label())
                        } else {
                            format!("{} {} update(s) available", count, content_type.singular())
                        };
                        self.status_toast = Some((msg, now + 4.5));
                    }
                }
                AppEvent::ModSearchResults(res) => {
                    self.mod_search_loading = false;
                    match res {
                        Ok((hits, total)) => {
                            self.mod_search_total = total;
                            self.queue_mod_icons(&hits);
                            self.mod_search_results = hits;
                        }
                        Err(e) => self.status_error = Some(e),
                    }
                }
                AppEvent::ModDetailLoaded(res) => {
                    self.mod_detail_loading = false;
                    match res {
                        Ok(pair) => {
                            if let Some(url) = pair.0.icon_url.as_ref().filter(|u| !u.is_empty()).cloned()
                                && !self.mod_icons.contains_key(&pair.0.id)
                                && !self.mod_icons_inflight.contains(&pair.0.id)
                            {
                                self.mod_icons_inflight.insert(pair.0.id.clone());
                                let pid = pair.0.id.clone();
                                let client = self.http_client();
                                let tx = self.tx.clone();
                                self.rt.spawn(async move {
                                    if let Ok(png_bytes) = fetch_icon_thumbnail(&client, &url).await {
                                        let _ = tx.send(AppEvent::ModIconLoaded {
                                            project_id: pid,
                                            png_bytes,
                                        });
                                    }
                                });
                            }
                            self.selected_mod_detail = Some(pair);
                        }
                        Err(e) => self.status_error = Some(e),
                    }
                }
                AppEvent::ModIconLoaded {
                    project_id,
                    png_bytes,
                } => {
                    self.mod_icons_inflight.remove(&project_id);
                    if self.mod_icons.len() > 160 {
                        self.mod_icons.clear();
                    }
                    self.mod_icons.insert(project_id, png_bytes);
                }
                AppEvent::ModMediaLoaded { url, result } => {
                    self.mod_media_inflight.remove(&url);
                    self.mod_media.insert(url, result.ok());
                }
                AppEvent::ModInstalled {
                    instance_id,
                    content_type,
                    project_key,
                    result,
                } => {
                    if let Some(k) = project_key {
                        self.installing_keys.remove(&k);
                    }
                    self.progress = None;
                    match result {
                        Ok(files) => {
                            self.scan_instance_content(&instance_id, content_type);
                            let now = self.egui_ctx.input(|i| i.time);
                            let msg = if files.len() == 1 {
                                format!("Installed {}", files[0])
                            } else {
                                format!(
                                    "Installed {} {} file(s)",
                                    files.len(),
                                    content_type.singular()
                                )
                            };
                            self.status_toast = Some((msg, now + 4.5));
                        }
                        Err(e) => {
                            self.status_error = Some(e);
                        }
                    }
                    trim_working_set();
                }
                AppEvent::MigrationCompleted(res) => {
                    self.migrate_modal.running = false;
                    match res {
                        Ok((new_inst, report)) => {
                            self.instances = self.config.load_instances();
                            self.migrate_modal.report = Some(report);
                            self.select_instance(&new_inst.id);
                        }
                        Err(e) => {
                            self.status_error = Some(e);
                        }
                    }
                    trim_working_set();
                }
                AppEvent::LaunchStarted {
                    instance_id,
                    name,
                    pid,
                } => {
                    self.game_state = GameState::Running { instance_id, pid };
                    self.progress = None;
                    self.game_logs
                        .push(format!("[Oxide] Launched {} (PID {})", name, pid));
                    trim_working_set();
                }
                AppEvent::LaunchFailed(e) => {
                    self.game_state = GameState::Idle;
                    self.progress = None;
                    self.status_error = Some(e.clone());
                    self.game_logs.push(format!("[ERR] {}", e));
                }
                AppEvent::GameLog(line) => {
                    self.game_logs.push(line);
                    if self.game_logs.len() > 2000 {
                        self.game_logs.drain(0..500);
                    }
                }
                AppEvent::GameExited(code) => {
                    self.game_state = GameState::Idle;
                    self.game_logs
                        .push(format!("[Oxide] Game exited (code: {:?})", code));
                }
                AppEvent::RuntimesLoaded { managed, system } => {
                    self.managed_runtimes = managed;
                    self.detected_java = system;
                }
                AppEvent::RuntimeInstalled(res) => {
                    self.installing_runtime = false;
                    self.progress = None;
                    match res {
                        Ok(_) => self.refresh_runtimes(),
                        Err(e) => self.status_error = Some(e),
                    }
                    trim_working_set();
                }
                AppEvent::RuntimeDeleted(res) => match res {
                    Ok(_) => self.refresh_runtimes(),
                    Err(e) => self.status_error = Some(e),
                },
                AppEvent::DataDirChanged(res) => {
                    self.data_dir_modal.moving = false;
                    self.progress = None;
                    match res {
                        Ok(new_path) => {
                            self.config.data_dir = new_path;
                            let _ = self.config.ensure_dirs();
                            let _ = self.config.save();
                            self.instances = self.config.load_instances();
                            self.selected_instance_id = None;
                            self.refresh_runtimes();
                            self.data_dir_modal = DataDirModal::default();
                            trim_working_set();
                        }
                        Err(e) => {
                            self.data_dir_modal.error = Some(e);
                        }
                    }
                }
                AppEvent::ReleasesLoaded(res) => {
                    self.updates_loading = false;
                    self.updates_checked = true;
                    match res {
                        Ok(list) => {
                            self.updates_error = None;
                            let cur = current_version();
                            self.update_available = list
                                .iter()
                                .find(|r| !r.prerelease && is_newer_version(&r.tag_name, cur))
                                .cloned();
                            self.releases = list;
                        }
                        Err(e) => {
                            self.updates_error = Some(e);
                        }
                    }
                }
                AppEvent::UpdateInstallerReady(res) => {
                    self.downloading_update = false;
                    self.progress = None;
                    match res {
                        Ok(path) => {
                            let _ = std::process::Command::new(&path)
                                .spawn()
                                .or_else(|_| open::that(&path).map(|_| unreachable!()));
                            self.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(e) => {
                            self.status_error = Some(e);
                        }
                    }
                }
                AppEvent::StatusError(e) => {
                    self.status_error = Some(e);
                }
            }
        }
    }
}

impl eframe::App for OxideApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.discord_rpc.shutdown();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events();
        self.frame_count = self.frame_count.saturating_add(1);
        if self.frame_count == 2 {
            trim_working_set();
        }

        if !self.runtimes_loaded && matches!(self.active_tab, NavTab::Runtimes | NavTab::Settings) {
            self.refresh_runtimes();
        }

        if self.progress.is_some()
            || self.account_form.busy
            || self.updates_loading
            || self.downloading_update
            || self.create_modal.loading_versions
            || self.migrate_modal.loading_versions
            || self.migrate_modal.running
            || self.mod_search_loading
            || self.mod_detail_loading
            || !self.mod_media_inflight.is_empty()
            || self.installing_runtime
            || self.mc_versions_loading
            || self.data_dir_modal.moving
            || matches!(self.game_state, GameState::Launching { .. })
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        crate::ui::icons::paint_app_background(ctx, ctx.screen_rect());
        draw_sidebar(self, ctx);

        if let Some((_, exp)) = self.status_toast
            && ctx.input(|i| i.time) > exp
        {
            self.status_toast = None;
        }

        if self.progress.is_some() || self.status_error.is_some() || self.status_toast.is_some() {
            egui::TopBottomPanel::bottom("status_bar")
                .frame(
                    egui::Frame::new()
                        .fill(CARD)
                        .inner_margin(egui::Margin::symmetric(14, 8))
                        .stroke(egui::Stroke::new(1.0_f32, BORDER)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(p) = &self.progress {
                            let frac = if p.total > 0 {
                                Some(p.current as f32 / p.total as f32)
                            } else {
                                None
                            };
                            win11_progress_bar(ui, frac, 220.0);
                            let label_txt = if p.total > 0 {
                                format!("{} ({}/{})", p.label, p.current, p.total)
                            } else {
                                p.label.clone()
                            };
                            ui.label(egui::RichText::new(label_txt).size(12.0).color(MUTED_FG));
                        }
                        if let Some((toast, _)) = &self.status_toast {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} {}",
                                    egui_phosphor::regular::CHECK_CIRCLE,
                                    toast
                                ))
                                .size(12.0)
                                .color(SUCCESS),
                            );
                        }
                        if let Some(err) = self.status_error.clone() {
                            ui.label(egui::RichText::new(&err).size(12.0).color(DESTRUCTIVE));
                            if ui.small_button("Dismiss").clicked() {
                                self.status_error = None;
                            }
                        }
                    });
                });
        }

        let now = ctx.input(|i| i.time);
        if self.active_tab != self.last_tab
            || self.selected_instance_id != self.last_selected_instance
        {
            if self.active_tab != NavTab::Instances || self.selected_instance_id != self.last_selected_instance {
                self.clear_mod_media();
            }
            self.last_tab = self.active_tab;
            self.last_selected_instance = self.selected_instance_id.clone();
            self.page_anim_start = Some(now);
        }

        let (page_opacity, page_offset_y) = if let Some(start) = self.page_anim_start {
            let elapsed = (now - start) as f32;
            const DUR: f32 = 0.16;
            if elapsed < DUR {
                let raw = (elapsed / DUR).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - raw).powi(3);
                ctx.request_repaint();
                (0.35 + 0.65 * ease, (1.0 - ease) * 6.0)
            } else {
                self.page_anim_start = None;
                (1.0, 0.0)
            }
        } else {
            (1.0, 0.0)
        };

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.multiply_opacity(page_opacity);
                if page_offset_y > 0.1 {
                    ui.add_space(page_offset_y);
                }
                match self.active_tab {
                    NavTab::Instances => draw_instances(self, ui),
                    NavTab::Runtimes => draw_runtimes(self, ui),
                    NavTab::Accounts => draw_accounts(self, ui),
                    NavTab::Settings => draw_settings(self, ui),
                    NavTab::Updates => draw_updates(self, ui),
                }
            });

        draw_create_instance_modal(self, ctx);
        draw_migrate_modal(self, ctx);
        draw_data_dir_modal(self, ctx);
        draw_add_account_modal(self, ctx);
        crate::ui::draw_confirm_modal(self, ctx);
    }
}
