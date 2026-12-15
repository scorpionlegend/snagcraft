use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// One item in the persistent library.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    /// File name inside the library folder.
    pub file: String,
    pub title: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Unix seconds.
    pub created: i64,
    /// "image" | "gif" | "snagx"
    pub kind: String,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Library {
    #[serde(default)]
    pub entries: Vec<Entry>,
}

pub fn library_dir() -> PathBuf {
    crate::config::config_dir().join("library")
}

fn index_path() -> PathBuf {
    crate::config::config_dir().join("library.json")
}

pub fn load() -> Library {
    std::fs::read(index_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(library: &Library) {
    let _ = std::fs::create_dir_all(library_dir());
    if let Ok(text) = serde_json::to_string_pretty(library) {
        let _ = std::fs::write(index_path(), text);
    }
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Copy `src` into the library folder (deduping the name) and return the stored name.
pub fn import_file(src: &std::path::Path) -> Result<String, String> {
    let dir = library_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create the library folder: {e}"))?;
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "capture".into());
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let mut name = format!("{stem}.{ext}");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{stem}_{n}.{ext}");
        n += 1;
    }
    std::fs::copy(src, dir.join(&name))
        .map_err(|e| format!("could not copy {} into the library: {e}", src.display()))?;
    Ok(name)
}
