//! Persistent per-mod, per-world key-value storage (`saves/<world>/smod-data/<mod_id>.json`).

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Maximum serialized storage size per mod (1 MiB).
pub const MAX_STORAGE_BYTES: usize = 1 << 20;
/// Maximum number of keys per mod.
pub const MAX_STORAGE_KEYS: usize = 4096;

#[derive(Clone, Debug, Default)]
pub struct ModStorage {
    path: Option<PathBuf>,
    data: BTreeMap<String, Value>,
    dirty: bool,
}

impl ModStorage {
    /// Load storage for `mod_id` inside `world_storage_dir` (`saves/<world>/smod-data`).
    /// When `world_storage_dir` is `None`, storage stays purely in memory (useful for tests).
    pub fn open(world_storage_dir: Option<&Path>, mod_id: &str) -> Self {
        let Some(dir) = world_storage_dir else {
            return Self::default();
        };
        let path = dir.join(format!("{mod_id}.json"));
        let data = std::fs::read_to_string(&path)
            .ok()
            .and_then(|txt| serde_json::from_str::<BTreeMap<String, Value>>(&txt).ok())
            .unwrap_or_default();
        Self {
            path: Some(path),
            data,
            dirty: false,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.data.get(key)
    }

    pub fn set(&mut self, key: String, value: Value) -> Result<(), String> {
        if key.is_empty() || key.len() > 128 {
            return Err("storage key must be 1..=128 bytes".into());
        }
        if !self.data.contains_key(&key) && self.data.len() >= MAX_STORAGE_KEYS {
            return Err("storage key limit reached".into());
        }
        let encoded = serde_json::to_vec(&value).map_err(|e| e.to_string())?;
        if encoded.len() > MAX_STORAGE_BYTES / 4 {
            return Err("storage value exceeds size limit".into());
        }
        self.data.insert(key, value);
        self.dirty = true;
        Ok(())
    }

    pub fn remove(&mut self, key: &str) -> bool {
        let removed = self.data.remove(key).is_some();
        if removed {
            self.dirty = true;
        }
        removed
    }

    pub fn keys(&self) -> Vec<String> {
        self.data.keys().cloned().collect()
    }

    /// Persist changes to disk if modified.
    pub fn flush(&mut self) -> Result<(), String> {
        if !self.dirty {
            return Ok(());
        }
        let Some(path) = &self.path else {
            self.dirty = false;
            return Ok(());
        };
        let bytes = serde_json::to_vec_pretty(&self.data).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_STORAGE_BYTES {
            return Err("mod storage exceeds 1 MiB limit".into());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
        if std::fs::rename(&tmp, path).is_err() {
            // Android /sdcard FUSE fallback: direct write if rename across FUSE fails.
            let _ = std::fs::remove_file(&tmp);
            std::fs::write(path, &bytes).map_err(|e| e.to_string())?;
        }
        self.dirty = false;
        Ok(())
    }
}
