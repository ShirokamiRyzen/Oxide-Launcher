use chrono::Utc;
use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, jlong, jstring, JNI_TRUE};
use oxide_core::auth::microsoft::{DeviceCodeInfo, poll_microsoft_login, request_device_code};
use oxide_core::auth::offline::create_offline_account;
use oxide_core::auth::skins::{
    cape_raw_cache_path, fetch_account_textures, head_cache_path, skin_cache_path,
    skin_model_cache_path,
};
use oxide_core::auth::yggdrasil::authenticate_yggdrasil;
use oxide_core::config::{ANDROID_DEFAULT_DATA_DIR, LauncherConfig, unique_instance_id};
use oxide_core::minecraft::launcher::prepare_android_launch_spec;
use oxide_core::minecraft::loaders::fabric;
use oxide_core::minecraft::loaders::forge;
use oxide_core::minecraft::mojang::{ensure_vanilla_version, fetch_version_manifest};
use oxide_core::models::{
    Account, AppEvent, ContentType, Instance, JvmPreset, LoaderType, ModrinthCategory, ModrinthHit,
    ModrinthSort,
};
use oxide_core::mods::modrinth::{install_mod_with_deps, search_mods};
use oxide_core::mods::scan_content_dir;
use oxide_core::updater::current_version;
use reqwest::Client;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tokio::runtime::Runtime;
use tokio::sync::mpsc;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();
static HTTP_CLIENT: OnceLock<Client> = OnceLock::new();
static DOWNLOAD_PROGRESS: OnceLock<Mutex<DownloadProgressState>> = OnceLock::new();

#[derive(Clone, Default, Serialize)]
struct DownloadProgressState {
    active: bool,
    stage: String,
    current: u64,
    total: u64,
    fraction: f32,
}

fn progress_store() -> &'static Mutex<DownloadProgressState> {
    DOWNLOAD_PROGRESS.get_or_init(|| Mutex::new(DownloadProgressState::default()))
}

fn set_progress_active(stage: &str) {
    if let Ok(mut p) = progress_store().lock() {
        p.active = true;
        p.stage = stage.to_string();
        p.current = 0;
        p.total = 0;
        p.fraction = 0.0;
    }
}

fn clear_progress() {
    if let Ok(mut p) = progress_store().lock() {
        p.active = false;
    }
}

fn spawn_progress_pump() -> mpsc::UnboundedSender<AppEvent> {
    let (tx, mut rx) = mpsc::unbounded_channel::<AppEvent>();
    rt().spawn(async move {
        while let Some(ev) = rx.recv().await {
            if let AppEvent::Progress(tp) = ev
                && let Ok(mut p) = progress_store().lock()
            {
                p.active = !tp.done;
                p.stage = tp.label;
                p.current = tp.current;
                p.total = tp.total;
                p.fraction = if tp.total > 0 {
                    (tp.current as f32 / tp.total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
        }
    });
    tx
}

fn rt() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Failed to initialize Tokio runtime")
    })
}

fn http_client() -> &'static Client {
    HTTP_CLIENT.get_or_init(|| {
        Client::builder()
            .user_agent(format!("Oxide-Launcher/{}", current_version()))
            .build()
            .expect("Failed to initialize HTTP client")
    })
}

#[derive(Serialize)]
struct OkEnvelope<'a, T: Serialize> {
    ok: bool,
    data: &'a T,
}

#[derive(Serialize)]
struct ErrEnvelope<'a> {
    ok: bool,
    error: &'a str,
}

fn ok_json<T: Serialize>(data: &T) -> String {
    serde_json::to_string(&OkEnvelope { ok: true, data }).unwrap_or_else(|e| {
        err_json(&format!("Serialization error: {e}"))
    })
}

fn err_json(msg: &str) -> String {
    serde_json::to_string(&ErrEnvelope {
        ok: false,
        error: msg,
    })
    .unwrap_or_else(|_| r#"{"ok":false,"error":"Unknown serialization error"}"#.to_string())
}

fn to_jstring(env: &mut JNIEnv<'_>, value: &str) -> jstring {
    match env.new_string(value) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

fn read_jstring(env: &mut JNIEnv<'_>, input: &JString<'_>) -> Result<String, String> {
    if input.is_null() {
        return Ok(String::new());
    }
    env.get_string(input)
        .map(|s| s.to_string_lossy().into_owned())
        .map_err(|e| format!("Invalid JNI string: {e}"))
}

fn parse_loader(s: &str) -> LoaderType {
    match s.trim().to_lowercase().as_str() {
        "fabric" => LoaderType::Fabric,
        "quilt" => LoaderType::Quilt,
        "forge" => LoaderType::Forge,
        "neoforge" => LoaderType::NeoForge,
        _ => LoaderType::Vanilla,
    }
}

fn parse_content_type(s: &str) -> ContentType {
    match s.trim().to_lowercase().as_str() {
        "resourcepack" | "resource_pack" => ContentType::ResourcePack,
        "shader" | "shaderpack" | "shader_pack" => ContentType::ShaderPack,
        _ => ContentType::Mod,
    }
}

fn parse_jvm_preset(s: &str) -> JvmPreset {
    match s.trim() {
        "LowLatencyZgc" => JvmPreset::LowLatencyZgc,
        "Default" => JvmPreset::Default,
        _ => JvmPreset::OptimizedG1,
    }
}

fn load_cfg(data_dir: &str, runtime_dir: Option<&str>) -> LauncherConfig {
    let data_path = PathBuf::from(data_dir);
    let rt_path = runtime_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    LauncherConfig::load_from_data_dir(&data_path, rt_path)
}

fn save_cfg(cfg: &LauncherConfig) -> Result<(), String> {
    cfg.save_to(&cfg.data_dir.join("config.json"))
        .map_err(|e| format!("Failed to save config.json: {e}"))
}

#[derive(Serialize)]
struct InitStorageData {
    version: String,
    data_dir: String,
    runtime_dir: String,
    accounts_count: usize,
    instances_count: usize,
}

#[derive(Serialize)]
struct AccountsListData {
    active_account_id: Option<String>,
    accounts: Vec<Account>,
}

#[derive(Serialize)]
struct DeviceCodeData {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: u64,
}

#[derive(Serialize)]
struct DownloadResultData {
    message: String,
    mc_version: String,
    loader: String,
}

#[derive(Serialize)]
struct ModrinthSearchData {
    hits: Vec<ModrinthHit>,
    total_hits: u64,
}

#[derive(Serialize)]
struct InstallFilesData {
    installed_files: Vec<String>,
}

#[derive(Serialize)]
struct InstalledContentDto {
    filename: String,
    path: String,
    enabled: bool,
    name: String,
}

#[derive(Serialize)]
struct AccountTexturesData {
    head_path: Option<String>,
    skin_path: Option<String>,
    cape_path: Option<String>,
    slim: bool,
}

#[derive(Serialize)]
struct InstalledJreData {
    name: String,
    path: String,
    major_version: u32,
    has_lib_jli: bool,
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeVersion<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    to_jstring(&mut env, current_version())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeDefaultDataDir<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    to_jstring(&mut env, ANDROID_DEFAULT_DATA_DIR)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeInitStorage<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    internal_runtime_dir: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let data_dir_str = read_jstring(&mut env, &data_dir)?;
        let runtime_dir_str = read_jstring(&mut env, &internal_runtime_dir)?;
        let cfg = load_cfg(&data_dir_str, Some(&runtime_dir_str));
        cfg.ensure_dirs()
            .map_err(|e| format!("Failed to create Oxide directories: {e}"))?;
        save_cfg(&cfg)?;
        let instances = cfg.load_instances();
        Ok(ok_json(&InitStorageData {
            version: current_version().to_string(),
            data_dir: cfg.data_dir.to_string_lossy().into_owned(),
            runtime_dir: cfg.runtimes_dir().to_string_lossy().into_owned(),
            accounts_count: cfg.accounts.len(),
            instances_count: instances.len(),
        }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeGetConfig<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let cfg = load_cfg(&dir, None);
        Ok(ok_json(&cfg))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeUpdateSettings<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    default_ram_mb: jint,
    max_downloads: jint,
    jvm_preset: JString<'local>,
    custom_jvm_args: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let preset_str = read_jstring(&mut env, &jvm_preset)?;
        let args_str = read_jstring(&mut env, &custom_jvm_args)?;
        let mut cfg = load_cfg(&dir, None);
        cfg.default_ram_mb = (default_ram_mb as u32).clamp(512, 16384);
        cfg.max_concurrent_downloads = (max_downloads as usize).clamp(1, 32);
        cfg.jvm_preset = parse_jvm_preset(&preset_str);
        cfg.custom_jvm_args = args_str.trim().to_string();
        save_cfg(&cfg)?;
        Ok(ok_json(&cfg))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeListAccounts<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let cfg = load_cfg(&dir, None);
        Ok(ok_json(&AccountsListData {
            active_account_id: cfg.active_account_id,
            accounts: cfg.accounts,
        }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeAddOfflineAccount<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    username: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let uname = read_jstring(&mut env, &username)?;
        if uname.trim().is_empty() {
            return Err("Username cannot be empty".to_string());
        }
        let mut cfg = load_cfg(&dir, None);
        let acc = create_offline_account(&uname);
        let id = acc.id.clone();
        cfg.accounts.push(acc);
        if cfg.active_account_id.is_none() {
            cfg.active_account_id = Some(id);
        }
        save_cfg(&cfg)?;
        Ok(ok_json(&AccountsListData {
            active_account_id: cfg.active_account_id,
            accounts: cfg.accounts,
        }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeLoginYggdrasil<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    api_url: JString<'local>,
    username: JString<'local>,
    password: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let url = read_jstring(&mut env, &api_url)?;
        let uname = read_jstring(&mut env, &username)?;
        let pass = read_jstring(&mut env, &password)?;
        if url.trim().is_empty() || uname.trim().is_empty() || pass.is_empty() {
            return Err("API URL, username, and password are required".to_string());
        }
        let acc = rt()
            .block_on(authenticate_yggdrasil(http_client(), &url, &uname, &pass))
            .map_err(|e| format!("{e:#}"))?;
        let mut cfg = load_cfg(&dir, None);
        cfg.accounts.retain(|a| a.uuid != acc.uuid);
        let id = acc.id.clone();
        cfg.accounts.push(acc);
        cfg.active_account_id = Some(id);
        save_cfg(&cfg)?;
        Ok(ok_json(&AccountsListData {
            active_account_id: cfg.active_account_id,
            accounts: cfg.accounts,
        }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeRequestMicrosoftDeviceCode<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let info = rt()
            .block_on(request_device_code(http_client()))
            .map_err(|e| format!("{e:#}"))?;
        Ok(ok_json(&DeviceCodeData {
            device_code: info.device_code,
            user_code: info.user_code,
            verification_uri: info.verification_uri,
            expires_in: info.expires_in,
            interval: info.interval,
        }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativePollMicrosoftLogin<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    device_code: JString<'local>,
    user_code: JString<'local>,
    verification_uri: JString<'local>,
    expires_in: jlong,
    interval: jlong,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let info = DeviceCodeInfo {
            device_code: read_jstring(&mut env, &device_code)?,
            user_code: read_jstring(&mut env, &user_code)?,
            verification_uri: read_jstring(&mut env, &verification_uri)?,
            expires_in: expires_in.max(60) as u64,
            interval: interval.max(1) as u64,
        };
        let acc = rt()
            .block_on(poll_microsoft_login(http_client(), &info))
            .map_err(|e| format!("{e:#}"))?;
        let mut cfg = load_cfg(&dir, None);
        cfg.accounts.retain(|a| a.uuid != acc.uuid);
        let id = acc.id.clone();
        cfg.accounts.push(acc);
        cfg.active_account_id = Some(id);
        save_cfg(&cfg)?;
        Ok(ok_json(&AccountsListData {
            active_account_id: cfg.active_account_id,
            accounts: cfg.accounts,
        }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeSetActiveAccount<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    account_id: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let aid = read_jstring(&mut env, &account_id)?;
        let mut cfg = load_cfg(&dir, None);
        cfg.active_account_id = Some(aid);
        save_cfg(&cfg)?;
        Ok(ok_json(&AccountsListData {
            active_account_id: cfg.active_account_id,
            accounts: cfg.accounts,
        }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeDeleteAccount<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    account_id: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let aid = read_jstring(&mut env, &account_id)?;
        let mut cfg = load_cfg(&dir, None);
        cfg.accounts.retain(|a| a.id != aid);
        if cfg.active_account_id.as_deref() == Some(aid.as_str()) {
            cfg.active_account_id = cfg.accounts.first().map(|a| a.id.clone());
        }
        save_cfg(&cfg)?;
        Ok(ok_json(&AccountsListData {
            active_account_id: cfg.active_account_id,
            accounts: cfg.accounts,
        }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeSetCustomCape<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    account_id: JString<'local>,
    cape_path: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let aid = read_jstring(&mut env, &account_id)?;
        let cape = read_jstring(&mut env, &cape_path)?;
        let mut cfg = load_cfg(&dir, None);
        let acc = cfg
            .accounts
            .iter_mut()
            .find(|a| a.id == aid)
            .ok_or_else(|| format!("Account '{aid}' not found"))?;
        acc.custom_cape_path = if cape.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(cape.trim()))
        };
        save_cfg(&cfg)?;
        Ok(ok_json(&AccountsListData {
            active_account_id: cfg.active_account_id,
            accounts: cfg.accounts,
        }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeListInstances<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let cfg = load_cfg(&dir, None);
        let instances = cfg.load_instances();
        Ok(ok_json(&instances))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeFetchMcVersions<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    include_snapshots: jboolean,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let show_all = include_snapshots == JNI_TRUE;
        let cfg = LauncherConfig::default();
        let mut versions = rt()
            .block_on(fetch_version_manifest(http_client(), &cfg))
            .map_err(|e| format!("{e:#}"))?;
        if !show_all {
            versions.retain(|v| v.kind == "release");
        }
        Ok(ok_json(&versions))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeFetchLoaderVersions<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    loader: JString<'local>,
    mc_version: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let loader_type = parse_loader(&read_jstring(&mut env, &loader)?);
        let mc_ver = read_jstring(&mut env, &mc_version)?;
        let versions: Vec<String> = match loader_type {
            LoaderType::Vanilla => Vec::new(),
            LoaderType::Fabric | LoaderType::Quilt => rt()
                .block_on(fabric::fetch_versions(http_client(), loader_type, &mc_ver))
                .map_err(|e| format!("{e:#}"))?,
            LoaderType::Forge | LoaderType::NeoForge => rt()
                .block_on(forge::fetch_versions(http_client(), loader_type, &mc_ver))
                .map_err(|e| format!("{e:#}"))?,
        };
        Ok(ok_json(&versions))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeCreateInstance<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    name: JString<'local>,
    mc_version: JString<'local>,
    loader: JString<'local>,
    loader_version: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let raw_name = read_jstring(&mut env, &name)?;
        let mc_ver = read_jstring(&mut env, &mc_version)?;
        let loader_type = parse_loader(&read_jstring(&mut env, &loader)?);
        let loader_ver_str = read_jstring(&mut env, &loader_version)?;

        let clean_name = if raw_name.trim().is_empty() {
            format!("{} {}", mc_ver, loader_type.display_name())
        } else {
            raw_name.trim().to_string()
        };

        let resolved_loader_ver = if loader_type == LoaderType::Vanilla {
            None
        } else if !loader_ver_str.trim().is_empty() {
            Some(loader_ver_str.trim().to_string())
        } else {
            let versions: Vec<String> = match loader_type {
                LoaderType::Fabric | LoaderType::Quilt => rt()
                    .block_on(fabric::fetch_versions(http_client(), loader_type, &mc_ver))
                    .map_err(|e| format!("{e:#}"))?,
                LoaderType::Forge | LoaderType::NeoForge => rt()
                    .block_on(forge::fetch_versions(http_client(), loader_type, &mc_ver))
                    .map_err(|e| format!("{e:#}"))?,
                LoaderType::Vanilla => Vec::new(),
            };
            let first = versions.into_iter().next().ok_or_else(|| {
                format!(
                    "No {} builds found for Minecraft {}",
                    loader_type.display_name(),
                    mc_ver
                )
            })?;
            Some(first)
        };

        let cfg = load_cfg(&dir, None);
        cfg.ensure_dirs().map_err(|e| format!("{e:#}"))?;
        let id = unique_instance_id(&cfg.instances_dir(), &clean_name);
        let inst = Instance {
            id,
            name: clean_name,
            mc_version: mc_ver,
            loader: loader_type,
            loader_version: resolved_loader_ver,
            java_path: None,
            ram_mb: None,
            created_at: Utc::now().to_rfc3339(),
        };
        cfg.save_instance(&inst).map_err(|e| format!("{e:#}"))?;
        Ok(ok_json(&inst))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeDeleteInstance<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    instance_id: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let iid = read_jstring(&mut env, &instance_id)?;
        let cfg = load_cfg(&dir, None);
        cfg.delete_instance(&iid).map_err(|e| format!("{e:#}"))?;
        Ok(ok_json(&true))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeGetProgress<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    let state = progress_store()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    to_jstring(&mut env, &ok_json(&state))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeDownloadInstanceFiles<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    instance_id: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let iid = read_jstring(&mut env, &instance_id)?;
        let cfg = load_cfg(&dir, None);
        let instances = cfg.load_instances();
        let inst = instances
            .into_iter()
            .find(|i| i.id == iid)
            .ok_or_else(|| format!("Instance '{iid}' not found"))?;

        set_progress_active(&format!("Preparing {}...", inst.mc_version));
        let tx = spawn_progress_pump();
        let res = rt().block_on(async {
            ensure_vanilla_version(http_client(), &cfg, &inst.mc_version, Some(&tx)).await?;
            match inst.loader {
                LoaderType::Fabric | LoaderType::Quilt => {
                    if let Some(lv) = inst.loader_version.as_deref() {
                        fabric::ensure_loader(
                            http_client(),
                            &cfg,
                            inst.loader,
                            &inst.mc_version,
                            lv,
                            Some(&tx),
                        )
                        .await?;
                    }
                }
                LoaderType::Vanilla | LoaderType::Forge | LoaderType::NeoForge => {}
            }
            Ok::<_, anyhow::Error>(())
        });
        drop(tx);
        clear_progress();
        res.map_err(|e| format!("{e:#}"))?;

        let msg = match inst.loader {
            LoaderType::Forge | LoaderType::NeoForge => format!(
                "Downloaded Vanilla {} files ({} processor requires Android JRE in Phase 4)",
                inst.mc_version,
                inst.loader.display_name()
            ),
            _ => format!(
                "Downloaded {} ({}) game files & libraries",
                inst.mc_version,
                inst.loader.display_name()
            ),
        };
        Ok(ok_json(&DownloadResultData {
            message: msg,
            mc_version: inst.mc_version,
            loader: inst.loader.display_name().to_string(),
        }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeSearchModrinth<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    kind: JString<'local>,
    query: JString<'local>,
    mc_version: JString<'local>,
    loader: JString<'local>,
    offset: jint,
    limit: jint,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let content_type = parse_content_type(&read_jstring(&mut env, &kind)?);
        let q = read_jstring(&mut env, &query)?;
        let mc_ver = read_jstring(&mut env, &mc_version)?;
        let loader_type = parse_loader(&read_jstring(&mut env, &loader)?);

        if content_type == ContentType::Mod && loader_type == LoaderType::Vanilla {
            return Err("Vanilla instances do not support mods.".to_string());
        }

        let (hits, total_hits) = rt()
            .block_on(search_mods(
                http_client(),
                content_type,
                &q,
                &mc_ver,
                loader_type,
                ModrinthSort::Downloads,
                ModrinthCategory::All,
                offset.max(0) as u32,
                limit.clamp(1, 50) as u32,
            ))
            .map_err(|e| format!("{e:#}"))?;
        Ok(ok_json(&ModrinthSearchData { hits, total_hits }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeInstallModrinth<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    instance_id: JString<'local>,
    kind: JString<'local>,
    project_id: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let iid = read_jstring(&mut env, &instance_id)?;
        let content_type = parse_content_type(&read_jstring(&mut env, &kind)?);
        let pid = read_jstring(&mut env, &project_id)?;

        let cfg = load_cfg(&dir, None);
        let inst = cfg
            .load_instances()
            .into_iter()
            .find(|i| i.id == iid)
            .ok_or_else(|| format!("Instance '{iid}' not found"))?;
        if content_type == ContentType::Mod && inst.loader == LoaderType::Vanilla {
            return Err("Vanilla instances do not support mods.".to_string());
        }
        let dest_dir = cfg.instance_content_dir(&inst.id, content_type);

        let installed_files = rt()
            .block_on(install_mod_with_deps(
                http_client(),
                content_type,
                &pid,
                &inst.mc_version,
                inst.loader,
                &dest_dir,
                None,
            ))
            .map_err(|e| format!("{e:#}"))?;
        Ok(ok_json(&InstallFilesData { installed_files }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeListInstalledContent<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    instance_id: JString<'local>,
    kind: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let iid = read_jstring(&mut env, &instance_id)?;
        let content_type = parse_content_type(&read_jstring(&mut env, &kind)?);
        let cfg = load_cfg(&dir, None);
        let content_dir = cfg.instance_content_dir(&iid, content_type);
        let items: Vec<InstalledContentDto> = scan_content_dir(&content_dir, content_type)
            .into_iter()
            .map(|m| InstalledContentDto {
                filename: m.filename,
                path: m.path.to_string_lossy().into_owned(),
                enabled: m.enabled,
                name: m.name,
            })
            .collect();
        Ok(ok_json(&items))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeToggleContent<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    file_path: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let path_str = read_jstring(&mut env, &file_path)?;
        let path = PathBuf::from(&path_str);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| "Invalid file path".to_string())?;
        let new_path = if name.ends_with(".disabled") {
            path.with_file_name(name.trim_end_matches(".disabled"))
        } else {
            path.with_file_name(format!("{name}.disabled"))
        };
        std::fs::rename(&path, &new_path).map_err(|e| format!("Failed to rename file: {e}"))?;
        Ok(ok_json(&new_path.to_string_lossy().into_owned()))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeDeleteContent<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    file_path: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let path_str = read_jstring(&mut env, &file_path)?;
        let path = PathBuf::from(&path_str);
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("Failed to delete file: {e}"))?;
        }
        Ok(ok_json(&true))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeFetchAccountTextures<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    account_id: JString<'local>,
    force_refresh: jboolean,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let aid = read_jstring(&mut env, &account_id)?;
        let force = force_refresh == JNI_TRUE;

        let cfg = load_cfg(&dir, None);
        let account = cfg
            .accounts
            .iter()
            .find(|a| a.id == aid)
            .cloned()
            .ok_or_else(|| format!("Account '{aid}' not found"))?;

        let skins_dir = cfg.skins_dir();
        let _ = std::fs::create_dir_all(&skins_dir);

        let head_p = head_cache_path(&skins_dir, &account.id);
        let skin_p = skin_cache_path(&skins_dir, &account.id);
        let cape_p = cape_raw_cache_path(&skins_dir, &account.id);
        let model_p = skin_model_cache_path(&skins_dir, &account.id);

        if !force && head_p.is_file() && skin_p.is_file() {
            let slim = std::fs::read_to_string(&model_p)
                .map(|s| s.trim() == "slim")
                .unwrap_or(false);
            return Ok(ok_json(&AccountTexturesData {
                head_path: Some(head_p.to_string_lossy().into_owned()),
                skin_path: Some(skin_p.to_string_lossy().into_owned()),
                cape_path: cape_p.is_file().then(|| cape_p.to_string_lossy().into_owned()),
                slim,
            }));
        }

        if matches!(account.kind, oxide_core::models::AccountKind::Offline) {
            return Ok(ok_json(&AccountTexturesData {
                head_path: None,
                skin_path: None,
                cape_path: None,
                slim: false,
            }));
        }

        let tex = rt()
            .block_on(fetch_account_textures(http_client(), &account, &skins_dir))
            .map_err(|e| format!("{e:#}"))?;

        let mut head_out = None;
        if let Some(bytes) = &tex.head_png
            && std::fs::write(&head_p, bytes).is_ok()
        {
            head_out = Some(head_p.to_string_lossy().into_owned());
        }

        let mut skin_out = None;
        if let Some(bytes) = &tex.skin_raw_png
            && std::fs::write(&skin_p, bytes).is_ok()
        {
            skin_out = Some(skin_p.to_string_lossy().into_owned());
        }

        let mut cape_out = None;
        if let Some(bytes) = &tex.cape_raw_png
            && std::fs::write(&cape_p, bytes).is_ok()
        {
            cape_out = Some(cape_p.to_string_lossy().into_owned());
        }

        let _ = std::fs::write(&model_p, if tex.is_slim { "slim" } else { "classic" });

        Ok(ok_json(&AccountTexturesData {
            head_path: head_out,
            skin_path: skin_out,
            cape_path: cape_out,
            slim: tex.is_slim,
        }))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativePrepareLaunch<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    instance_id: JString<'local>,
    account_id: JString<'local>,
    width: jint,
    height: jint,
    renderer_lib: JString<'local>,
    android_natives_dir: JString<'local>,
    java_major: jint,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let dir = read_jstring(&mut env, &data_dir)?;
        let iid = read_jstring(&mut env, &instance_id)?;
        let aid = read_jstring(&mut env, &account_id)?;
        let renderer = read_jstring(&mut env, &renderer_lib)?;
        let natives_str = read_jstring(&mut env, &android_natives_dir)?;

        let cfg = load_cfg(&dir, None);
        let inst = cfg
            .load_instances()
            .into_iter()
            .find(|i| i.id == iid)
            .ok_or_else(|| format!("Instance '{iid}' not found"))?;

        let account = if !aid.trim().is_empty() {
            cfg.accounts.iter().find(|a| a.id == aid).cloned()
        } else {
            cfg.active_account().cloned()
        }
        .ok_or_else(|| "No active account selected. Add an account in the Accounts tab first.".to_string())?;

        let natives_path = PathBuf::from(&natives_str);
        set_progress_active(&format!("Preparing {}...", inst.mc_version));
        let tx = spawn_progress_pump();
        let spec_res = rt().block_on(prepare_android_launch_spec(
            http_client(),
            &cfg,
            &inst,
            &account,
            width.max(320) as u32,
            height.max(240) as u32,
            &renderer,
            &natives_path,
            java_major.max(8) as u32,
            Some(&tx),
        ));
        drop(tx);
        clear_progress();
        let spec = spec_res.map_err(|e| format!("{e:#}"))?;

        Ok(ok_json(&spec))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

fn find_libjli_exists(dir: &std::path::Path) -> bool {
    [
        "lib/libjli.so",
        "lib/jli/libjli.so",
        "lib/aarch64/libjli.so",
        "lib/aarch64/jli/libjli.so",
        "jre/lib/aarch64/jli/libjli.so",
    ]
    .iter()
    .any(|rel| dir.join(rel).is_file())
}

fn parse_jre_major_from_release(dir: &std::path::Path, fallback_name: &str) -> u32 {
    if let Ok(text) = std::fs::read_to_string(dir.join("release")) {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("JAVA_VERSION=") {
                let ver = rest.trim().trim_matches('"');
                let mut parts = ver.split('.');
                let first = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                if first == 1 {
                    return parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(8);
                }
                if first > 0 {
                    return first;
                }
            }
        }
    }
    let lower = fallback_name.to_lowercase();
    if lower.contains("25") {
        25
    } else if lower.contains("21") {
        21
    } else if lower.contains("17") {
        17
    } else if lower.contains('8') {
        8
    } else {
        21
    }
}

fn set_jre_exec_permissions(dir: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fn walk(p: &std::path::Path) {
            let Ok(entries) = std::fs::read_dir(p) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path);
                } else if path.is_file() {
                    let in_bin = path
                        .parent()
                        .and_then(|par| par.file_name())
                        .and_then(|n| n.to_str())
                        == Some("bin");
                    let is_so = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.ends_with(".so") || n.contains(".so."));
                    if (in_bin || is_so)
                        && let Ok(meta) = std::fs::metadata(&path)
                    {
                        let mut perms = meta.permissions();
                        perms.set_mode(0o755);
                        let _ = std::fs::set_permissions(&path, perms);
                    }
                }
            }
        }
        walk(dir);
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
    }
}

fn sanitize_jre_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        "android-jre".to_string()
    } else {
        trimmed.to_string()
    }
}

fn extract_tar_reader<R: std::io::Read>(reader: R, dest: &std::path::Path) -> Result<(), String> {
    let mut archive = tar::Archive::new(reader);
    let entries = archive
        .entries()
        .map_err(|e| format!("Failed to read tar entries: {e}"))?;

    for entry_res in entries {
        let mut entry = entry_res.map_err(|e| format!("Corrupt tar entry: {e}"))?;
        let rel_path = entry
            .path()
            .map_err(|e| format!("Invalid tar entry path: {e}"))?
            .into_owned();

        let mut clean_rel = PathBuf::new();
        for comp in rel_path.components() {
            match comp {
                std::path::Component::Normal(seg) => clean_rel.push(seg),
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_) => {
                    return Err(format!("Unsafe path in archive: {}", rel_path.display()));
                }
            }
        }
        if clean_rel.as_os_str().is_empty() {
            continue;
        }

        let out_path = dest.join(&clean_rel);
        let entry_type = entry.header().entry_type();
        if entry_type.is_dir() {
            std::fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed to create dir {}: {e}", out_path.display()))?;
        } else if entry_type.is_symlink() {
            #[cfg(unix)]
            {
                if let Ok(Some(target)) = entry.link_name() {
                    if let Some(parent) = out_path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = std::fs::remove_file(&out_path);
                    let _ = std::os::unix::fs::symlink(target, &out_path);
                }
            }
        } else if entry_type.is_file() {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create parent dir: {e}"))?;
            }
            let mut out_file = std::fs::File::create(&out_path)
                .map_err(|e| format!("Failed to create {}: {e}", out_path.display()))?;
            std::io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("Failed to extract {}: {e}", out_path.display()))?;
        }
    }
    Ok(())
}

fn extract_jre_archive(
    archive_path: &std::path::Path,
    dest_root: &std::path::Path,
    name: &str,
) -> Result<InstalledJreData, String> {
    std::fs::create_dir_all(dest_root)
        .map_err(|e| format!("Failed to create runtimes dir: {e}"))?;

    let clean_name = sanitize_jre_name(name);
    let temp_dir = dest_root.join(format!(".tmp_{clean_name}"));
    if temp_dir.exists() {
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
    std::fs::create_dir_all(&temp_dir)
        .map_err(|e| format!("Failed to create temp extract dir: {e}"))?;

    let file = std::fs::File::open(archive_path)
        .map_err(|e| format!("Failed to open archive {}: {e}", archive_path.display()))?;
    let mut magic = [0u8; 6];
    let n = std::io::Read::read(&mut &file, &mut magic).unwrap_or(0);
    drop(file);

    let lower = archive_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    let is_xz = (n >= 6 && magic == [0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00])
        || lower.ends_with(".tar.xz")
        || lower.ends_with(".txz")
        || lower.ends_with(".xz");
    let is_gz = (n >= 2 && magic[0] == 0x1F && magic[1] == 0x8B)
        || lower.ends_with(".tar.gz")
        || lower.ends_with(".tgz");
    let is_zip = (n >= 2 && magic[0] == b'P' && magic[1] == b'K') || lower.ends_with(".zip");

    if is_xz {
        let f = std::fs::File::open(archive_path)
            .map_err(|e| format!("Failed to open .tar.xz: {e}"))?;
        let mut buf_reader = std::io::BufReader::new(f);
        let mut tar_bytes = Vec::new();
        lzma_rs::xz_decompress(&mut buf_reader, &mut tar_bytes)
            .map_err(|e| format!("XZ decompression failed: {e}"))?;
        extract_tar_reader(std::io::Cursor::new(tar_bytes), &temp_dir)?;
    } else if is_gz {
        let f = std::fs::File::open(archive_path)
            .map_err(|e| format!("Failed to open .tar.gz: {e}"))?;
        let gz = flate2::read::GzDecoder::new(std::io::BufReader::new(f));
        extract_tar_reader(gz, &temp_dir)?;
    } else if is_zip {
        let f = std::fs::File::open(archive_path)
            .map_err(|e| format!("Failed to open .zip: {e}"))?;
        let mut zip = zip::ZipArchive::new(std::io::BufReader::new(f))
            .map_err(|e| format!("Invalid zip archive: {e}"))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| format!("Zip error: {e}"))?;
            let Some(rel_path) = entry.enclosed_name() else {
                continue;
            };
            let out_path = temp_dir.join(rel_path);
            if entry.is_dir() {
                std::fs::create_dir_all(&out_path)
                    .map_err(|e| format!("Failed to create dir: {e}"))?;
            } else {
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("Failed to create parent dir: {e}"))?;
                }
                let mut out_file = std::fs::File::create(&out_path)
                    .map_err(|e| format!("Failed to create file: {e}"))?;
                std::io::copy(&mut entry, &mut out_file)
                    .map_err(|e| format!("Failed to write file: {e}"))?;
            }
        }
    } else {
        let _ = std::fs::remove_dir_all(&temp_dir);
        return Err("Unsupported JRE archive format. Use .tar.xz, .tar.gz, or .zip.".to_string());
    }

    // Unwrap single top-level directory if present
    let top_entries: Vec<PathBuf> = std::fs::read_dir(&temp_dir)
        .map_err(|e| format!("Failed to inspect extracted JRE: {e}"))?
        .flatten()
        .map(|e| e.path())
        .collect();
    let final_dir = dest_root.join(&clean_name);
    if final_dir.exists() {
        let _ = std::fs::remove_dir_all(&final_dir);
    }

    if top_entries.len() == 1 && top_entries[0].is_dir() {
        if std::fs::rename(&top_entries[0], &final_dir).is_err() {
            return Err("Failed to move extracted JRE directory".to_string());
        }
        let _ = std::fs::remove_dir_all(&temp_dir);
    } else if std::fs::rename(&temp_dir, &final_dir).is_err() {
        return Err("Failed to finalize extracted JRE directory".to_string());
    }

    set_jre_exec_permissions(&final_dir);
    let has_lib_jli = find_libjli_exists(&final_dir);
    let major_version = parse_jre_major_from_release(&final_dir, &clean_name);

    Ok(InstalledJreData {
        name: clean_name,
        path: final_dir.to_string_lossy().into_owned(),
        major_version,
        has_lib_jli,
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeInstallAndroidJreArchive<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    archive_path: JString<'local>,
    dest_root: JString<'local>,
    name: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let arch = read_jstring(&mut env, &archive_path)?;
        let root = read_jstring(&mut env, &dest_root)?;
        let jre_name = read_jstring(&mut env, &name)?;
        let res = extract_jre_archive(std::path::Path::new(&arch), std::path::Path::new(&root), &jre_name)?;
        Ok(ok_json(&res))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_oxide_launcher_bridge_OxideBridge_nativeDownloadAndroidJre<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    major: jint,
    dest_root: JString<'local>,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let root_str = read_jstring(&mut env, &dest_root)?;
        let root = std::path::Path::new(&root_str);
        std::fs::create_dir_all(root)
            .map_err(|e| format!("Failed to create runtimes dir: {e}"))?;

        let major_u = match major {
            8 | 17 | 21 | 25 => major as u32,
            _ => return Err(format!("Unsupported Android JRE version: Java {major}")),
        };

        let url = format!(
            "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download/jre{major_u}-android-arm64.tar.xz"
        );
        let temp_archive = root.join(format!(".download_jre{major_u}.tar.xz"));

        rt().block_on(async {
            let resp = http_client()
                .get(&url)
                .send()
                .await
                .map_err(|e| format!("Download request failed: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("Download failed: HTTP {}", resp.status().as_u16()));
            }
            let bytes = resp
                .bytes()
                .await
                .map_err(|e| format!("Failed to read JRE bytes: {e}"))?;
            std::fs::write(&temp_archive, &bytes)
                .map_err(|e| format!("Failed to write temp archive: {e}"))?;
            Ok::<_, String>(())
        })?;

        let jre_name = format!("jre{major_u}-android-arm64");
        let res = extract_jre_archive(&temp_archive, root, &jre_name);
        let _ = std::fs::remove_file(&temp_archive);
        Ok(ok_json(&res?))
    })();
    to_jstring(&mut env, &out.unwrap_or_else(|e| err_json(&e)))
}
