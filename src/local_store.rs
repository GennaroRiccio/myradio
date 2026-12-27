//! Persistence of recent local files on disk.
//!
//! Stores the last 50 played local files in a JSON file in the
//! application data folder (same as favorites/history).
//! Loading is tolerant: missing or corrupted files produce an
//! empty list.

use std::io;
use std::path::PathBuf;

use crate::radio::Station;

/// Name of the application data subfolder.
const APP_DIR: &str = "myradio";

/// Name of the local files file.
const FILE_NAME: &str = "local.json";

/// Maximum number of local file entries kept.
const MAX_LOCAL: usize = 50;

/// Access to the local files file.
#[derive(Debug, Clone)]
pub struct LocalStore {
    path: Option<PathBuf>,
}

impl LocalStore {
    /// Create the store with the system's default data path.
    #[must_use]
    pub fn new() -> Self {
        Self {
            path: default_path(),
        }
    }

    /// Create the store with an explicit path (used by tests).
    #[must_use]
    pub fn with_path(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    /// Path of the local files file, if a data folder is available.
    #[must_use]
    pub fn path(&self) -> Option<&PathBuf> {
        self.path.as_ref()
    }

    /// Load recent local files from disk (most recent first).
    ///
    /// Missing or non-decodable file → empty list.
    #[must_use]
    pub fn load(&self) -> Vec<Station> {
        let Some(path) = &self.path else {
            return Vec::new();
        };
        let Ok(json) = std::fs::read_to_string(path) else {
            return Vec::new();
        };
        let Ok(stations) = serde_json::from_str::<Vec<Station>>(&json) else {
            tracing::warn!(path = %path.display(), "invalid local files file");
            return Vec::new();
        };
        stations
    }

    /// Add a local file to the recent list, prepending to the list.
    /// Deduplicates by station id (moves the most recent play to the top).
    /// Truncates to [`MAX_LOCAL`] entries.
    pub fn add(&mut self, station: &Station) {
        let mut entries = self.load();
        entries.retain(|e| e.id != station.id);
        entries.insert(0, station.clone());
        entries.truncate(MAX_LOCAL);
        let _ = self.save(&entries);
    }

    /// Save local files entries to disk (atomic write).
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the folder cannot be created or the file is
    /// not writable.
    pub fn save(&self, entries: &[Station]) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(entries)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

impl Default for LocalStore {
    fn default() -> Self {
        Self::new()
    }
}

/// Determine the local files file path for the current platform.
fn default_path() -> Option<PathBuf> {
    let base = data_dir()?;
    Some(base.join(APP_DIR).join(FILE_NAME))
}

/// Return the base user data folder for the current platform.
fn data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            if !xdg.is_empty() {
                return Some(PathBuf::from(xdg));
            }
        }
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
        })
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(PathBuf::from)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::LocalStore;
    use crate::radio::Station;

    fn station(id: &str) -> Station {
        Station {
            id: id.to_string(),
            name: format!("Local {id}"),
            url_resolved: format!("file:///path/{id}.mp3"),
            url: format!("file:///path/{id}.mp3"),
            favicon: String::new(),
            homepage: String::new(),
            country: "Local".to_string(),
            countrycode: "XX".to_string(),
            geo_lat: None,
            geo_long: None,
            state: String::new(),
            language: "local".to_string(),
            codec: "MP3".to_string(),
            bitrate: 128,
            tags: vec!["local".to_string()],
            votes: 0,
            hls: false,
        }
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        let uniq = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("orologio di sistema non valido")
            .as_nanos();
        std::env::temp_dir().join(format!("myradio-test-{name}-{uniq}.json"))
    }

    #[test]
    fn add_and_load_roundtrip() {
        let path = temp_path("roundtrip");
        let mut store = LocalStore::with_path(path.clone());
        store.add(&station("a"));
        store.add(&station("b"));
        let loaded = store.load();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].id, "b");
        assert_eq!(loaded[1].id, "a");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn add_deduplicates_by_id() {
        let path = temp_path("dedup");
        let mut store = LocalStore::with_path(path.clone());
        store.add(&station("a"));
        store.add(&station("b"));
        store.add(&station("a"));
        let loaded = store.load();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].id, "a");
        assert_eq!(loaded[1].id, "b");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn load_missing_file_returns_empty() {
        let store = LocalStore::with_path(temp_path("missing"));
        assert!(
            store.load().is_empty(),
            "missing file should return empty list"
        );
    }

    #[test]
    fn save_creates_parent_directories() {
        let path = temp_path("nested").join("sub").join("local.json");
        let mut store = LocalStore::with_path(path.clone());
        store.add(&station("x"));
        assert!(path.exists());
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn save_is_atomic_and_leaves_no_temp_file() {
        let path = temp_path("atomic");
        let mut store = LocalStore::with_path(path.clone());
        store.add(&station("x"));
        assert!(path.exists());
        assert!(
            !path.with_extension("tmp").exists(),
            "temp file must have been renamed away"
        );
        std::fs::remove_file(&path).ok();
    }
}
