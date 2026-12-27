//! Persistence of saved music folders on disk.
//!
//! Stores a list of folder paths that the user has added as music libraries.
//! Loading is tolerant: missing or corrupted files produce an empty list.

use std::io;
use std::path::PathBuf;

/// Name of the application data subfolder.
const APP_DIR: &str = "myradio";

/// Name of the folders file.
const FILE_NAME: &str = "folders.json";

/// Access to the folders file.
#[derive(Debug, Clone)]
pub struct FolderStore {
    path: Option<PathBuf>,
}

impl FolderStore {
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

    /// Path of the folders file, if a data folder is available.
    #[must_use]
    pub fn path(&self) -> Option<&PathBuf> {
        self.path.as_ref()
    }

    /// Load saved folders from disk.
    ///
    /// Missing or non-decodable file → empty list.
    #[must_use]
    pub fn load(&self) -> Vec<PathBuf> {
        let Some(path) = &self.path else {
            return Vec::new();
        };
        let Ok(json) = std::fs::read_to_string(path) else {
            return Vec::new();
        };
        let Ok(folders) = serde_json::from_str::<Vec<PathBuf>>(&json) else {
            tracing::warn!(path = %path.display(), "invalid folders file");
            return Vec::new();
        };
        folders
    }

    /// Add a folder to the saved list. Deduplicates by path.
    pub fn add(&mut self, folder: &PathBuf) {
        let mut folders = self.load();
        if !folders.iter().any(|f| f == folder) {
            folders.push(folder.clone());
            let _ = self.save(&folders);
        }
    }

    /// Remove a folder from the saved list.
    pub fn remove(&mut self, folder: &PathBuf) {
        let mut folders = self.load();
        folders.retain(|f| f != folder);
        let _ = self.save(&folders);
    }

    /// Save folders to disk (atomic write).
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the folder cannot be created or the file is
    /// not writable.
    pub fn save(&self, folders: &[PathBuf]) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(folders)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

impl Default for FolderStore {
    fn default() -> Self {
        Self::new()
    }
}

/// Determine the folders file path for the current platform.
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

    use super::FolderStore;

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
        let mut store = FolderStore::with_path(path.clone());
        let folder_a = std::path::PathBuf::from("/music/a");
        let folder_b = std::path::PathBuf::from("/music/b");
        store.add(&folder_a);
        store.add(&folder_b);
        let loaded = store.load();
        assert_eq!(loaded.len(), 2);
        assert!(loaded.contains(&folder_a));
        assert!(loaded.contains(&folder_b));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn add_deduplicates() {
        let path = temp_path("dedup");
        let mut store = FolderStore::with_path(path.clone());
        let folder = std::path::PathBuf::from("/music/a");
        store.add(&folder);
        store.add(&folder);
        let loaded = store.load();
        assert_eq!(loaded.len(), 1);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn remove_folder() {
        let path = temp_path("remove");
        let mut store = FolderStore::with_path(path.clone());
        let folder = std::path::PathBuf::from("/music/a");
        store.add(&folder);
        store.remove(&folder);
        let loaded = store.load();
        assert!(loaded.is_empty(), "list should be empty after remove");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn load_missing_file_returns_empty() {
        let store = FolderStore::with_path(temp_path("missing"));
        assert!(
            store.load().is_empty(),
            "missing file should return empty list"
        );
    }
}
