pub mod parser;
pub mod query;
pub mod store;

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{env, path::PathBuf, sync::LazyLock};

pub static LOCALE: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../src/localization.json")).unwrap());
pub static THEMES: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../src/themes.json")).unwrap());
pub fn t(lang: &str, key: &str) -> &'static str {
    LOCALE["messages"][lang][key]
        .as_str()
        .unwrap_or("ModelTide")
}
pub fn hash(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn identity() -> String {
    let dir = env::var("MODELTIDE_DATA_DIR")
        .or_else(|_| env::var("USERPROFILE"))
        .expect("USERPROFILE");
    format!("modeltide-{}", &hash(dir)[..16])
}
pub fn data_dir() -> PathBuf {
    env::var_os("MODELTIDE_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("APPDATA").expect("APPDATA")).join("ModelTide")
        })
}
pub fn codex_dir() -> PathBuf {
    env::var_os("MODELTIDE_CODEX_DIR")
        .or_else(|| env::var_os("CODEX_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("USERPROFILE").expect("USERPROFILE")).join(".codex")
        })
}
pub fn sibling(name: &str) -> PathBuf {
    env::current_exe().unwrap().with_file_name(name)
}
pub fn arg(prefix: &str) -> Option<String> {
    env::args().find_map(|s| s.strip_prefix(prefix).map(str::to_owned))
}
pub mod ipc;
pub mod platform;
pub mod service;
pub mod update;
pub mod window;
