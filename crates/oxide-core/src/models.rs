use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Content category managed per instance (Mods, Resource Packs, Shader Packs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ContentType {
    #[default]
    Mod,
    ResourcePack,
    ShaderPack,
}

impl ContentType {
    pub fn project_type(&self) -> &'static str {
        match self {
            Self::Mod => "mod",
            Self::ResourcePack => "resourcepack",
            Self::ShaderPack => "shader",
        }
    }

    pub fn folder_name(&self) -> &'static str {
        match self {
            Self::Mod => "mods",
            Self::ResourcePack => "resourcepacks",
            Self::ShaderPack => "shaderpacks",
        }
    }

    pub fn file_ext(&self) -> &'static str {
        match self {
            Self::Mod => ".jar",
            Self::ResourcePack | Self::ShaderPack => ".zip",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Mod => "Mods",
            Self::ResourcePack => "Resource Packs",
            Self::ShaderPack => "Shader Packs",
        }
    }

    pub fn singular(&self) -> &'static str {
        match self {
            Self::Mod => "Mod",
            Self::ResourcePack => "Resource Pack",
            Self::ShaderPack => "Shader Pack",
        }
    }
}

/// JVM garbage-collection / performance preset for launching Minecraft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum JvmPreset {
    #[default]
    OptimizedG1,
    LowLatencyZgc,
    Default,
}

/// Supported Minecraft mod loaders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LoaderType {
    #[default]
    Vanilla,
    Fabric,
    Quilt,
    Forge,
    NeoForge,
}

impl LoaderType {
    pub fn display_name(&self) -> &'static str {
        match self {
            LoaderType::Vanilla => "Vanilla",
            LoaderType::Fabric => "Fabric",
            LoaderType::Quilt => "Quilt",
            LoaderType::Forge => "Forge",
            LoaderType::NeoForge => "NeoForge",
        }
    }

    pub fn modrinth_slug(&self) -> Option<&'static str> {
        match self {
            LoaderType::Vanilla => None,
            LoaderType::Fabric => Some("fabric"),
            LoaderType::Quilt => Some("quilt"),
            LoaderType::Forge => Some("forge"),
            LoaderType::NeoForge => Some("neoforge"),
        }
    }
}

/// A Minecraft game instance profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: LoaderType,
    pub loader_version: Option<String>,
    pub java_path: Option<String>,
    pub ram_mb: Option<u32>,
    pub created_at: String,
}

/// Authentication provider type for an account.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum AccountKind {
    Offline,
    Yggdrasil {
        api_url: String,
        client_token: String,
        access_token: String,
    },
    /// Official Microsoft / Mojang OAuth2 account.
    Official {
        #[serde(default)]
        access_token: String,
        #[serde(default)]
        refresh_token: String,
    },
}

/// A user account stored in the launcher.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub kind: AccountKind,
    #[serde(default)]
    pub custom_cape_path: Option<PathBuf>,
}

/// Modrinth version metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthVersion {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub date_published: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub files: Vec<ModrinthFile>,
    #[serde(default)]
    pub dependencies: Vec<ModrinthDependency>,
}

impl ModrinthVersion {
    pub fn primary_file(&self) -> Option<&ModrinthFile> {
        self.files
            .iter()
            .find(|f| f.primary)
            .or_else(|| self.files.first())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthFile {
    pub hashes: ModrinthHashes,
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthHashes {
    pub sha1: String,
    #[serde(default)]
    pub sha512: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthDependency {
    pub version_id: Option<String>,
    pub project_id: Option<String>,
    pub dependency_type: String,
}

/// Modrinth search hit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub downloads: u64,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub follows: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModrinthSort {
    #[default]
    Downloads,
    Relevance,
    Newest,
    Updated,
    Follows,
}

impl ModrinthSort {
    pub const ALL: [ModrinthSort; 5] = [
        Self::Downloads,
        Self::Relevance,
        Self::Newest,
        Self::Updated,
        Self::Follows,
    ];

    pub fn api_value(&self) -> &'static str {
        match self {
            Self::Downloads => "downloads",
            Self::Relevance => "relevance",
            Self::Newest => "newest",
            Self::Updated => "updated",
            Self::Follows => "follows",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Downloads => "Most Downloaded",
            Self::Relevance => "Relevance",
            Self::Newest => "Newest",
            Self::Updated => "Recently Updated",
            Self::Follows => "Most Followed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModrinthCategory {
    #[default]
    All,
    Optimization,
    Utility,
    Adventure,
    Decoration,
    Magic,
    Technology,
    Equipment,
    Worldgen,
    Library,
}

impl ModrinthCategory {
    pub const ALL: [ModrinthCategory; 10] = [
        Self::All,
        Self::Optimization,
        Self::Utility,
        Self::Adventure,
        Self::Decoration,
        Self::Magic,
        Self::Technology,
        Self::Equipment,
        Self::Worldgen,
        Self::Library,
    ];

    pub fn slug(&self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Optimization => Some("optimization"),
            Self::Utility => Some("utility"),
            Self::Adventure => Some("adventure"),
            Self::Decoration => Some("decoration"),
            Self::Magic => Some("magic"),
            Self::Technology => Some("technology"),
            Self::Equipment => Some("equipment"),
            Self::Worldgen => Some("worldgen"),
            Self::Library => Some("library"),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::All => "All Categories",
            Self::Optimization => "Optimization",
            Self::Utility => "Utility",
            Self::Adventure => "Adventure",
            Self::Decoration => "Decoration",
            Self::Magic => "Magic",
            Self::Technology => "Technology",
            Self::Equipment => "Equipment",
            Self::Worldgen => "World Gen",
            Self::Library => "Library",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthLicense {
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthGalleryItem {
    pub url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

/// Decoded RGBA frame for mod overview images and animated GIFs.
#[derive(Debug, Clone)]
pub struct MediaFrame {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub delay_ms: u32,
}

/// Full Modrinth project details for the detail view.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthProjectDetail {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub followers: u64,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub wiki_url: Option<String>,
    #[serde(default)]
    pub issues_url: Option<String>,
    #[serde(default)]
    pub license: Option<ModrinthLicense>,
    #[serde(default)]
    pub gallery: Vec<ModrinthGalleryItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthSearchResponse {
    pub hits: Vec<ModrinthHit>,
    pub total_hits: u64,
}

/// An installed mod jar on disk.
#[derive(Debug, Clone)]
pub struct InstalledMod {
    pub filename: String,
    pub path: PathBuf,
    pub sha1: String,
    pub enabled: bool,
    pub name: String,
    pub project_id: Option<String>,
    pub installed_version_id: Option<String>,
    pub update_available: Option<ModrinthVersion>,
}

/// A mod successfully updated during Copy & Update migration.
#[derive(Debug, Clone)]
pub struct MigratedMod {
    pub new_filename: String,
    pub version_number: String,
}

/// A mod skipped during Copy & Update migration.
#[derive(Debug, Clone)]
pub struct SkippedMod {
    pub filename: String,
    pub reason: String,
}

/// Summary of an instance Copy & Update operation.
#[derive(Debug, Clone)]
pub struct MigrationReport {
    pub new_instance_name: String,
    pub target_mc_version: String,
    pub target_loader: LoaderType,
    pub updated: Vec<MigratedMod>,
    pub skipped: Vec<SkippedMod>,
    pub dependencies_added: Vec<String>,
}

/// Progress indicator for background tasks.
#[derive(Debug, Clone, Default)]
pub struct TaskProgress {
    pub label: String,
    pub current: u64,
    pub total: u64,
    pub done: bool,
}

/// Java distribution vendor for managed runtimes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JavaVendor {
    Temurin,
    Zulu,
    GraalVM,
}

impl JavaVendor {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Temurin => "Eclipse Temurin",
            Self::Zulu => "Azul Zulu",
            Self::GraalVM => "GraalVM",
        }
    }

    pub fn slug(&self) -> &'static str {
        match self {
            Self::Temurin => "temurin",
            Self::Zulu => "zulu",
            Self::GraalVM => "graalvm",
        }
    }
}

/// A Java runtime downloaded and managed by Oxide-Launcher.
#[derive(Debug, Clone)]
pub struct ManagedRuntime {
    pub id: String,
    pub vendor: JavaVendor,
    pub major_version: u32,
    pub raw_version: String,
    pub java_exe: PathBuf,
    pub dir: PathBuf,
}

/// Java runtime discovered on the system.
#[derive(Debug, Clone)]
pub struct JavaInstallation {
    pub path: PathBuf,
    pub major_version: u32,
}

/// Minecraft version entry from Mojang manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McVersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub release_time: Option<String>,
}

/// Events sent from async worker tasks to the UI thread.
#[derive(Debug)]
pub enum AppEvent {
    Progress(TaskProgress),
    McVersionsLoaded(Result<Vec<McVersionEntry>, String>),
    LoaderVersionsLoaded {
        loader: LoaderType,
        mc_version: String,
        result: Result<Vec<String>, String>,
    },
    MicrosoftDeviceCode(Result<crate::auth::microsoft::DeviceCodeInfo, String>),
    AccountAdded(Result<Account, String>),
    AccountRefreshed(Result<Account, String>),
    AccountTexturesLoaded {
        account_id: String,
        head_png: Option<Vec<u8>>,
        cape_png: Option<Vec<u8>>,
        skin_raw_png: Option<Vec<u8>>,
        cape_raw_png: Option<Vec<u8>>,
        is_slim: bool,
    },
    ModsScanned {
        instance_id: String,
        content_type: ContentType,
        mods: Vec<InstalledMod>,
    },
    ModUpdatesChecked {
        instance_id: String,
        content_type: ContentType,
        updates: std::collections::HashMap<String, ModrinthVersion>,
        error: Option<String>,
    },
    InstalledModrinthResolved {
        instance_id: String,
        content_type: ContentType,
        installed_versions: std::collections::HashMap<String, ModrinthVersion>,
        latest_versions: std::collections::HashMap<String, ModrinthVersion>,
    },
    ModSearchResults(Result<(Vec<ModrinthHit>, u64), String>),
    ModDetailLoaded(Result<(ModrinthProjectDetail, Vec<ModrinthVersion>), String>),
    ModIconLoaded {
        project_id: String,
        png_bytes: Vec<u8>,
    },
    ModMediaLoaded {
        url: String,
        result: Result<Vec<MediaFrame>, String>,
    },
    ModInstalled {
        instance_id: String,
        content_type: ContentType,
        project_key: Option<String>,
        result: Result<Vec<String>, String>,
    },
    MigrationCompleted(Result<(Instance, MigrationReport), String>),
    LaunchStarted {
        instance_id: String,
        name: String,
        pid: u32,
    },
    LaunchFailed(String),
    GameLog(String),
    GameExited(Option<i32>),
    RuntimesLoaded {
        managed: Vec<ManagedRuntime>,
        system: Vec<JavaInstallation>,
    },
    RuntimeInstalled(Result<ManagedRuntime, String>),
    RuntimeDeleted(Result<String, String>),
    DataDirChanged(Result<PathBuf, String>),
    ReleasesLoaded(Result<Vec<GithubRelease>, String>),
    UpdateInstallerReady(Result<PathBuf, String>),
    StatusError(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GithubRelease {
    pub tag_name: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub body: String,
    pub html_url: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}
