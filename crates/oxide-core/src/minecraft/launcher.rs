use crate::auth::skins::start_cape_proxy;
use crate::auth::yggdrasil::{ensure_authlib_injector, prefetch_yggdrasil_metadata};
use crate::config::LauncherConfig;
use crate::minecraft::java::{detect_java_installations, probe_java, resolve_java_path};
use crate::minecraft::runtime::scan_managed_runtimes;
use crate::minecraft::loaders::{LoaderProfile, fabric, forge};
use crate::minecraft::mojang::{
    MojangVersionJson, current_os_name, ensure_vanilla_version, maven_coord_to_path, rules_allow,
};
use crate::models::{Account, AccountKind, AppEvent, Instance, JvmPreset, LoaderType};
use anyhow::{Context, Result, anyhow};
use reqwest::Client;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use tokio::sync::mpsc;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

/// Prepares all game files, mod loader, natives, and spawns the Minecraft JVM process.
pub async fn prepare_and_launch(
    client: &Client,
    config: &LauncherConfig,
    instance: &Instance,
    account: &Account,
    tx: mpsc::UnboundedSender<AppEvent>,
) -> Result<Child> {
    let runtimes_dir = config.runtimes_dir();
    let managed_runtimes =
        tokio::task::spawn_blocking(move || scan_managed_runtimes(&runtimes_dir)).await?;
    let detected_java = tokio::task::spawn_blocking(detect_java_installations).await?;
    let java_path = resolve_java_path(
        instance.java_path.as_deref(),
        config.java_path.as_deref(),
        &managed_runtimes,
        &detected_java,
        &instance.mc_version,
    );

    // 1. Vanilla files
    let vanilla = ensure_vanilla_version(client, config, &instance.mc_version, Some(&tx)).await?;

    // 2. Mod loader
    let loader_profile: Option<LoaderProfile> = match instance.loader {
        LoaderType::Vanilla => None,
        LoaderType::Fabric | LoaderType::Quilt => {
            let lv = instance
                .loader_version
                .as_deref()
                .ok_or_else(|| anyhow!("Missing loader version for {}", instance.loader.display_name()))?;
            Some(
                fabric::ensure_loader(
                    client,
                    config,
                    instance.loader,
                    &instance.mc_version,
                    lv,
                    Some(&tx),
                )
                .await?,
            )
        }
        LoaderType::Forge | LoaderType::NeoForge => {
            let lv = instance
                .loader_version
                .as_deref()
                .ok_or_else(|| anyhow!("Missing loader version for {}", instance.loader.display_name()))?;
            Some(
                forge::ensure_loader(
                    client,
                    config,
                    instance.loader,
                    &instance.mc_version,
                    lv,
                    &java_path,
                    Some(&tx),
                )
                .await?,
            )
        }
    };

    // 3. Authlib-injector for Yggdrasil accounts and/or custom cape proxy
    let yggdrasil_agent = if let Some(cape_path) = &account.custom_cape_path
        && let Ok(cape_bytes) = tokio::fs::read(cape_path).await
    {
        let jar = ensure_authlib_injector(client, &config.tools_dir()).await?;
        let port = start_cape_proxy(client.clone(), account.clone(), cape_bytes).await?;
        Some((jar, format!("http://127.0.0.1:{}", port)))
    } else if let AccountKind::Yggdrasil { api_url, .. } = &account.kind {
        let jar = ensure_authlib_injector(client, &config.tools_dir()).await?;
        Some((jar, api_url.clone()))
    } else {
        None
    };

    // 4. Extract natives
    let natives_dir = config.natives_dir(&instance.id);
    extract_natives(&vanilla, &config.libraries_dir(), &natives_dir)?;

    // 5. Build classpath (loader libraries take priority over vanilla for same group:artifact)
    let classpath = build_classpath(
        &vanilla,
        loader_profile.as_ref(),
        &config.libraries_dir(),
        &config
            .versions_dir()
            .join(&instance.mc_version)
            .join(format!("{}.jar", instance.mc_version)),
    );

    let mc_dir = config.instance_mc_dir(&instance.id);
    std::fs::create_dir_all(&mc_dir)?;

    let asset_index_id = vanilla
        .asset_index
        .as_ref()
        .map(|a| a.id.clone())
        .or_else(|| vanilla.assets.clone())
        .unwrap_or_else(|| "legacy".into());

    let access_token = match &account.kind {
        AccountKind::Yggdrasil { access_token, .. } => access_token.clone(),
        AccountKind::Official { access_token, .. } => access_token.clone(),
        AccountKind::Offline => "0".to_string(),
    };
    let user_type = match &account.kind {
        AccountKind::Official { .. } => "msa",
        _ => "mojang",
    };

    let sep = if cfg!(target_os = "windows") { ";" } else { ":" };
    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", account.username.clone());
    vars.insert("version_name", instance.mc_version.clone());
    vars.insert("game_directory", mc_dir.to_string_lossy().to_string());
    vars.insert("assets_root", config.assets_dir().to_string_lossy().to_string());
    vars.insert("assets_index_name", asset_index_id);
    vars.insert("auth_uuid", account.uuid.clone());
    vars.insert("auth_access_token", access_token);
    vars.insert("user_type", user_type.into());
    vars.insert("version_type", "Oxide".into());
    vars.insert("natives_directory", natives_dir.to_string_lossy().to_string());
    vars.insert("launcher_name", "Oxide-Launcher".into());
    vars.insert("launcher_version", env!("CARGO_PKG_VERSION").into());
    vars.insert("classpath", classpath);
    vars.insert(
        "library_directory",
        config.libraries_dir().to_string_lossy().to_string(),
    );
    vars.insert("classpath_separator", sep.to_string());
    vars.insert("user_properties", "{}".into());

    // 6. Assemble JVM arguments with performance preset
    let ram = instance.ram_mb.unwrap_or(config.default_ram_mb);
    let java_for_probe = java_path.clone();
    let java_major = tokio::task::spawn_blocking(move || probe_java(&java_for_probe))
        .await
        .ok()
        .flatten()
        .map(|p| p.major_version)
        .unwrap_or(21);

    let mut jvm_args = build_perf_jvm_args(
        config.jvm_preset,
        ram,
        java_major,
        &config.custom_jvm_args,
    );

    if let Some((agent_jar, api_url)) = yggdrasil_agent {
        jvm_args.push("-Dauthlibinjector.side=client".into());
        if let Some(prefetched) = prefetch_yggdrasil_metadata(client, &api_url).await {
            jvm_args.push(format!("-Dauthlibinjector.yggdrasil.prefetched={}", prefetched));
        }
        jvm_args.push(format!(
            "-javaagent:{}={}",
            agent_jar.to_string_lossy(),
            api_url
        ));
    }

    if let Some(args) = &vanilla.arguments {
        for v in &args.jvm {
            collect_arg_value(v, &vars, &mut jvm_args);
        }
    } else {
        jvm_args.push(format!("-Djava.library.path={}", natives_dir.to_string_lossy()));
        jvm_args.push("-cp".into());
        jvm_args.push(vars["classpath"].clone());
    }

    if let Some(lp) = &loader_profile {
        for a in &lp.jvm_args {
            let sub = substitute_vars(a, &vars);
            if !jvm_args.contains(&sub) {
                jvm_args.push(sub);
            }
        }
    }

    // 7. Assemble Game arguments
    let mut game_args = Vec::new();
    if let Some(args) = &vanilla.arguments {
        for v in &args.game {
            collect_arg_value(v, &vars, &mut game_args);
        }
    } else if let Some(legacy) = &vanilla.minecraft_arguments {
        for part in legacy.split_whitespace() {
            game_args.push(substitute_vars(part, &vars));
        }
    }

    if let Some(lp) = &loader_profile {
        for a in &lp.game_args {
            let sub = substitute_vars(a, &vars);
            if !game_args.contains(&sub) {
                game_args.push(sub);
            }
        }
    }

    game_args.push("--width".into());
    game_args.push(config.window_width.to_string());
    game_args.push("--height".into());
    game_args.push(config.window_height.to_string());
    if config.fullscreen {
        game_args.push("--fullscreen".into());
    }

    let main_class = loader_profile
        .as_ref()
        .map(|l| l.main_class.clone())
        .unwrap_or(vanilla.main_class);

    if config.prefer_dgpu {
        ensure_high_perf_gpu(&java_path);
    }

    let mut cmd = Command::new(&java_path);
    cmd.current_dir(&mc_dir)
        .args(&jvm_args)
        .arg(&main_class)
        .args(&game_args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(not(target_os = "windows"))]
    if config.prefer_dgpu {
        cmd.env("DRI_PRIME", "1")
            .env("__NV_PRIME_RENDER_OFFLOAD", "1")
            .env("__GLX_VENDOR_LIBRARY_NAME", "nvidia");
    }

    #[cfg(target_os = "windows")]
    {
        let mut flags = 0x08000000u32; // CREATE_NO_WINDOW
        if config.high_priority {
            flags |= 0x00008000; // ABOVE_NORMAL_PRIORITY_CLASS
        }
        cmd.creation_flags(flags);
    }

    let mut child = cmd
        .spawn()
        .with_context(|| format!("Failed to launch Java at {}", java_path.display()))?;

    if let Some(stdout) = child.stdout.take() {
        let tx_out = tx.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let _ = tx_out.send(AppEvent::GameLog(line));
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let tx_err = tx.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let _ = tx_err.send(AppEvent::GameLog(format!("[ERR] {}", line)));
            }
        });
    }

    Ok(child)
}

fn collect_arg_value(val: &serde_json::Value, vars: &HashMap<&str, String>, out: &mut Vec<String>) {
    match val {
        serde_json::Value::String(s) => out.push(substitute_vars(s, vars)),
        serde_json::Value::Object(obj) => {
            if let Some(rules_val) = obj.get("rules")
                && let Ok(rules) =
                    serde_json::from_value::<Vec<crate::minecraft::mojang::Rule>>(rules_val.clone())
                && !rules_allow(&rules)
            {
                return;
            }
            if let Some(v) = obj.get("value") {
                match v {
                    serde_json::Value::String(s) => out.push(substitute_vars(s, vars)),
                    serde_json::Value::Array(arr) => {
                        for item in arr {
                            if let Some(s) = item.as_str() {
                                out.push(substitute_vars(s, vars));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn substitute_vars(input: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = input.to_string();
    for (k, v) in vars {
        let pat = format!("${{{}}}", k);
        if out.contains(&pat) {
            out = out.replace(&pat, v);
        }
    }
    out
}

fn build_classpath(
    vanilla: &MojangVersionJson,
    loader: Option<&LoaderProfile>,
    libraries_dir: &Path,
    client_jar: &Path,
) -> String {
    let mut seen_artifacts: HashSet<String> = HashSet::new();
    let mut paths: Vec<String> = Vec::new();

    // Loader libraries first so they override vanilla if same group:artifact
    if let Some(lp) = loader {
        for lib in &lp.libraries {
            if !rules_allow(&lib.rules) {
                continue;
            }
            if let Some(key) = artifact_key(&lib.name)
                && !seen_artifacts.insert(key)
            {
                continue;
            }
            if let Some(rel) = maven_coord_to_path(&lib.name) {
                let p = libraries_dir.join(rel);
                if p.exists() {
                    paths.push(p.to_string_lossy().to_string());
                }
            }
        }
    }

    for lib in &vanilla.libraries {
        if !rules_allow(&lib.rules) {
            continue;
        }
        if let Some(key) = artifact_key(&lib.name)
            && !seen_artifacts.insert(key)
        {
            continue;
        }
        let rel = lib
            .downloads
            .as_ref()
            .and_then(|d| d.artifact.as_ref())
            .and_then(|a| a.path.clone())
            .or_else(|| maven_coord_to_path(&lib.name));

        if let Some(r) = rel {
            let p = libraries_dir.join(r);
            if p.exists() {
                paths.push(p.to_string_lossy().to_string());
            }
        }
    }

    if client_jar.exists() {
        paths.push(client_jar.to_string_lossy().to_string());
    }

    let sep = if cfg!(target_os = "windows") { ";" } else { ":" };
    paths.join(sep)
}

fn artifact_key(coord: &str) -> Option<String> {
    let parts: Vec<&str> = coord.split(':').collect();
    if parts.len() >= 2 {
        let classifier = parts.get(3).copied().unwrap_or("");
        Some(format!("{}:{}:{}", parts[0], parts[1], classifier))
    } else {
        None
    }
}

fn extract_natives(
    vanilla: &MojangVersionJson,
    libraries_dir: &Path,
    natives_dir: &Path,
) -> Result<()> {
    std::fs::create_dir_all(natives_dir)?;
    let os_name = current_os_name();

    for lib in &vanilla.libraries {
        if !rules_allow(&lib.rules) {
            continue;
        }
        let Some(dl) = &lib.downloads else { continue };
        let Some(natives_map) = &lib.natives else { continue };
        let Some(classifier_tpl) = natives_map.get(os_name) else {
            continue;
        };
        let Some(classifiers) = &dl.classifiers else {
            continue;
        };
        let key = classifier_tpl.replace(
            "${arch}",
            if cfg!(target_pointer_width = "64") {
                "64"
            } else {
                "32"
            },
        );
        let Some(art) = classifiers.get(&key) else { continue };
        let rel = art
            .path
            .clone()
            .unwrap_or_else(|| format!("natives/{}-{}.jar", lib.name.replace(':', "_"), key));
        let jar_path = libraries_dir.join(rel);
        if !jar_path.exists() {
            continue;
        }
        let file = std::fs::File::open(&jar_path)?;
        let mut archive = zip::ZipArchive::new(file)?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry.name().to_string();
            if entry.is_dir() || name.starts_with("META-INF/") {
                continue;
            }
            let out_path = natives_dir.join(&name);
            if let Some(p) = out_path.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut out = std::fs::File::create(out_path)?;
            std::io::copy(&mut entry, &mut out)?;
        }
    }
    Ok(())
}

/// Registers `java.exe` for High Performance Dedicated GPU in Windows Graphics Settings.
fn ensure_high_perf_gpu(java_path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let resolved = std::fs::canonicalize(java_path).unwrap_or_else(|_| java_path.to_path_buf());
        let exe_str = resolved
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_string();
        let mut reg = Command::new("reg.exe");
        reg.args([
            "add",
            r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences",
            "/v",
            &exe_str,
            "/t",
            "REG_SZ",
            "/d",
            "GpuPreference=2;",
            "/f",
        ]);
        reg.creation_flags(0x08000000);
        let _ = reg.output();
    }
    #[cfg(not(target_os = "windows"))]
    let _ = java_path;
}

/// Builds tuned JVM GC and memory flags for Minecraft frame-time stability.
pub fn build_perf_jvm_args(
    preset: JvmPreset,
    ram_mb: u32,
    java_major: u32,
    custom_args: &str,
) -> Vec<String> {
    let mut args = vec![format!("-Xmx{}M", ram_mb)];

    let effective_preset = match preset {
        JvmPreset::LowLatencyZgc if java_major < 21 => JvmPreset::OptimizedG1,
        other => other,
    };

    match effective_preset {
        JvmPreset::OptimizedG1 => {
            args.extend([
                format!("-Xms{}M", ram_mb),
                "-XX:+UnlockExperimentalVMOptions".into(),
                "-XX:+UseG1GC".into(),
                "-XX:G1NewSizePercent=20".into(),
                "-XX:G1ReservePercent=20".into(),
                "-XX:MaxGCPauseMillis=50".into(),
                "-XX:G1HeapRegionSize=32M".into(),
                "-XX:+AlwaysPreTouch".into(),
                "-XX:+ParallelRefProcEnabled".into(),
                "-XX:+DisableExplicitGC".into(),
                "-XX:+PerfDisableSharedMem".into(),
            ]);
        }
        JvmPreset::LowLatencyZgc => {
            args.extend([
                format!("-Xms{}M", ram_mb),
                "-XX:+UseZGC".into(),
                "-XX:+AlwaysPreTouch".into(),
                "-XX:+DisableExplicitGC".into(),
                "-XX:+PerfDisableSharedMem".into(),
            ]);
        }
        JvmPreset::Default => {
            args.push(format!("-Xms{}M", (ram_mb / 2).max(512)));
        }
    }

    for token in custom_args.split_whitespace() {
        args.push(token.to_string());
    }

    args
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AndroidLaunchSpec {
    pub main_class: String,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub game_dir: String,
    pub natives_dir: String,
    pub mc_version: String,
    pub required_java_major: u32,
}

/// Prepares all game files, mod loader, and builds a full JVM launch specification for Android.
#[allow(clippy::too_many_arguments)]
pub async fn prepare_android_launch_spec(
    client: &Client,
    config: &LauncherConfig,
    instance: &Instance,
    account: &Account,
    width: u32,
    height: u32,
    renderer_lib: &str,
    android_natives_dir: &Path,
    java_major: u32,
    tx: Option<&mpsc::UnboundedSender<AppEvent>>,
) -> Result<AndroidLaunchSpec> {
    let ver_dir = config.versions_dir().join(&instance.mc_version);
    let ver_json_path = ver_dir.join(format!("{}.json", instance.mc_version));
    let ver_jar_path = ver_dir.join(format!("{}.jar", instance.mc_version));

    let vanilla = if ver_json_path.is_file()
        && ver_jar_path.is_file()
        && let Ok(raw) = std::fs::read_to_string(&ver_json_path)
        && let Ok(parsed) = serde_json::from_str::<MojangVersionJson>(&raw)
    {
        parsed
    } else {
        ensure_vanilla_version(client, config, &instance.mc_version, tx).await?
    };

    let loader_profile: Option<LoaderProfile> = match instance.loader {
        LoaderType::Vanilla => None,
        LoaderType::Fabric | LoaderType::Quilt => {
            let lv = instance
                .loader_version
                .as_deref()
                .ok_or_else(|| anyhow!("Missing loader version for {}", instance.loader.display_name()))?;
            Some(
                fabric::ensure_loader(
                    client,
                    config,
                    instance.loader,
                    &instance.mc_version,
                    lv,
                    tx,
                )
                .await?,
            )
        }
        LoaderType::Forge | LoaderType::NeoForge => {
            return Err(anyhow!(
                "{} requires running Java installer processors which are not yet supported on Android.",
                instance.loader.display_name()
            ));
        }
    };

    let yggdrasil_agent = if let Some(cape_path) = &account.custom_cape_path
        && let Ok(cape_bytes) = tokio::fs::read(cape_path).await
    {
        let jar = ensure_authlib_injector(client, &config.tools_dir()).await?;
        let port = start_cape_proxy(client.clone(), account.clone(), cape_bytes).await?;
        Some((jar, format!("http://127.0.0.1:{}", port)))
    } else if let AccountKind::Yggdrasil { api_url, .. } = &account.kind {
        let jar = ensure_authlib_injector(client, &config.tools_dir()).await?;
        Some((jar, api_url.clone()))
    } else {
        None
    };

    let classpath = build_classpath(
        &vanilla,
        loader_profile.as_ref(),
        &config.libraries_dir(),
        &config
            .versions_dir()
            .join(&instance.mc_version)
            .join(format!("{}.jar", instance.mc_version)),
    );

    let mc_dir = config.instance_mc_dir(&instance.id);
    std::fs::create_dir_all(&mc_dir)?;

    let asset_index_id = vanilla
        .asset_index
        .as_ref()
        .map(|a| a.id.clone())
        .or_else(|| vanilla.assets.clone())
        .unwrap_or_else(|| "legacy".into());

    let access_token = match &account.kind {
        AccountKind::Yggdrasil { access_token, .. } => access_token.clone(),
        AccountKind::Official { access_token, .. } => access_token.clone(),
        AccountKind::Offline => "0".to_string(),
    };
    let user_type = match &account.kind {
        AccountKind::Official { .. } => "msa",
        _ => "mojang",
    };

    let natives_str = android_natives_dir.to_string_lossy().to_string();
    let game_dir_str = mc_dir.to_string_lossy().to_string();

    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", account.username.clone());
    vars.insert("version_name", instance.mc_version.clone());
    vars.insert("game_directory", game_dir_str.clone());
    vars.insert("assets_root", config.assets_dir().to_string_lossy().to_string());
    vars.insert("assets_index_name", asset_index_id);
    vars.insert("auth_uuid", account.uuid.clone());
    vars.insert("auth_access_token", access_token);
    vars.insert("user_type", user_type.into());
    vars.insert("version_type", "Oxide".into());
    vars.insert("natives_directory", natives_str.clone());
    vars.insert("launcher_name", "Oxide-Launcher".into());
    vars.insert("launcher_version", env!("CARGO_PKG_VERSION").into());
    vars.insert("classpath", classpath);
    vars.insert(
        "library_directory",
        config.libraries_dir().to_string_lossy().to_string(),
    );
    vars.insert("classpath_separator", ":".to_string());
    vars.insert("user_properties", "{}".into());

    let ram = instance.ram_mb.unwrap_or(config.default_ram_mb);
    let mut jvm_args = build_perf_jvm_args(
        config.jvm_preset,
        ram,
        java_major,
        &config.custom_jvm_args,
    );

    jvm_args.push(format!("-Djava.library.path={}", natives_str));
    jvm_args.push(format!("-Dorg.lwjgl.librarypath={}", natives_str));
    if !renderer_lib.trim().is_empty() {
        jvm_args.push(format!("-Dorg.lwjgl.opengl.libname={}", renderer_lib.trim()));
    }
    jvm_args.push(format!("-Duser.home={}", game_dir_str));
    jvm_args.push("-Dos.name=Linux".into());

    if let Some((agent_jar, api_url)) = yggdrasil_agent {
        jvm_args.push("-Dauthlibinjector.side=client".into());
        if let Some(prefetched) = prefetch_yggdrasil_metadata(client, &api_url).await {
            jvm_args.push(format!("-Dauthlibinjector.yggdrasil.prefetched={}", prefetched));
        }
        jvm_args.push(format!(
            "-javaagent:{}={}",
            agent_jar.to_string_lossy(),
            api_url
        ));
    }

    if let Some(args) = &vanilla.arguments {
        let mut raw_jvm = Vec::new();
        for v in &args.jvm {
            collect_arg_value(v, &vars, &mut raw_jvm);
        }
        let mut skip_next = false;
        for a in raw_jvm {
            if skip_next {
                skip_next = false;
                continue;
            }
            if a.starts_with("-Djava.library.path=") {
                continue;
            }
            if a == "-cp" {
                skip_next = true;
                continue;
            }
            jvm_args.push(a);
        }
    }

    jvm_args.push("-cp".into());
    jvm_args.push(vars["classpath"].clone());

    if let Some(lp) = &loader_profile {
        for a in &lp.jvm_args {
            let sub = substitute_vars(a, &vars);
            if !jvm_args.contains(&sub) {
                jvm_args.push(sub);
            }
        }
    }

    let mut game_args = Vec::new();
    if let Some(args) = &vanilla.arguments {
        for v in &args.game {
            collect_arg_value(v, &vars, &mut game_args);
        }
    } else if let Some(legacy) = &vanilla.minecraft_arguments {
        for part in legacy.split_whitespace() {
            game_args.push(substitute_vars(part, &vars));
        }
    }

    if let Some(lp) = &loader_profile {
        for a in &lp.game_args {
            let sub = substitute_vars(a, &vars);
            if !game_args.contains(&sub) {
                game_args.push(sub);
            }
        }
    }

    game_args.push("--width".into());
    game_args.push(width.max(320).to_string());
    game_args.push("--height".into());
    game_args.push(height.max(240).to_string());

    let main_class = loader_profile
        .as_ref()
        .map(|l| l.main_class.clone())
        .unwrap_or(vanilla.main_class);

    Ok(AndroidLaunchSpec {
        main_class,
        jvm_args,
        game_args,
        game_dir: game_dir_str,
        natives_dir: natives_str,
        mc_version: instance.mc_version.clone(),
        required_java_major: crate::minecraft::java::required_java_major(&instance.mc_version),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_perf_jvm_args() {
        let g1 = build_perf_jvm_args(JvmPreset::OptimizedG1, 4096, 21, "-Dfoo=bar");
        assert!(g1.contains(&"-Xmx4096M".to_string()));
        assert!(g1.contains(&"-Xms4096M".to_string()));
        assert!(g1.contains(&"-XX:+UseG1GC".to_string()));
        assert!(g1.contains(&"-XX:+AlwaysPreTouch".to_string()));
        assert!(g1.contains(&"-Dfoo=bar".to_string()));

        let zgc = build_perf_jvm_args(JvmPreset::LowLatencyZgc, 4096, 25, "");
        assert!(zgc.contains(&"-XX:+UseZGC".to_string()));

        // Java 17 falls back from ZGC to OptimizedG1
        let fallback = build_perf_jvm_args(JvmPreset::LowLatencyZgc, 4096, 17, "");
        assert!(fallback.contains(&"-XX:+UseG1GC".to_string()));
    }
}
