pub mod fabric;
pub mod forge;

use crate::minecraft::mojang::MojangLibrary;

/// Unified loader profile merged on top of Vanilla Mojang version metadata.
#[derive(Debug, Clone)]
pub struct LoaderProfile {
    pub main_class: String,
    pub libraries: Vec<MojangLibrary>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
}
