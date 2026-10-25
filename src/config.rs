use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const CONFIG_FILENAME: &str = "komical.toml";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct KomicalConfig {
    /// Base directory for downloads and database (default: ".")
    pub base_path: String,
    pub view_mode: String,
    /// Delay in ms between API requests to avoid rate limiting (default: 10)
    pub throttle_ms: u64,
    pub preload_ahead: usize,
    /// Number of concurrent downloads (default: 4)
    pub concurrent_downloads: usize,
    /// Network timeout in seconds (default: 15)
    pub network_timeout_secs: u64,
    /// Notification timeout in seconds. 0 means infinite (until keypress) (default: 2)
    pub notification_timeout_secs: u64,
    /// Path to a local MP3 file for background audio
    pub local_music_path: String,
    pub theme: String,
    pub reduced_motion: bool,
    pub auto_hide_hud_secs: u64,
    pub prefetch_at_percent: u8,
    pub cache_limit_mb: u64,
    pub brightness: i32,
    pub contrast: f32,
    pub sharpness: f32,
    pub reader_background: String,
}

impl Default for KomicalConfig {
    fn default() -> Self {
        Self {
            base_path: ".".to_string(),
            view_mode: "fit".to_string(),
            throttle_ms: 10,
            preload_ahead: 5,
            concurrent_downloads: 4,
            network_timeout_secs: 15,
            notification_timeout_secs: 2,
            local_music_path: "".to_string(),
            theme: "sakura".to_string(),
            reduced_motion: false,
            auto_hide_hud_secs: 4,
            prefetch_at_percent: 80,
            cache_limit_mb: 512,
            brightness: 0,
            contrast: 0.0,
            sharpness: 0.0,
            reader_background: "theme".to_string(),
        }
    }
}

impl KomicalConfig {
    /// Load config from `komical.toml` in the current directory.
    /// Falls back to defaults if file doesn't exist or is malformed.
    pub fn load() -> Self {
        let path = PathBuf::from(CONFIG_FILENAME);
        if path.exists() {
            if let Ok(contents) = std::fs::read_to_string(&path) {
                if let Ok(config) = toml::from_str::<KomicalConfig>(&contents) {
                    return config;
                }
            }
        }
        // Preserve a malformed config for diagnosis instead of overwriting it.
        let default = Self::default();
        if !path.exists() {
            let _ = default.save();
        }
        default
    }

    /// Save current config to `komical.toml`
    pub fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let contents = toml::to_string_pretty(self)?;
        std::fs::write(CONFIG_FILENAME, contents)?;
        Ok(())
    }

    /// Returns the downloads directory path
    pub fn downloads_dir(&self) -> PathBuf {
        PathBuf::from(&self.base_path).join("downloads")
    }

    /// Returns the database file path
    pub fn db_path(&self) -> PathBuf {
        PathBuf::from(&self.base_path).join("komical.db")
    }

    pub fn cache_dir(&self) -> PathBuf {
        std::env::temp_dir().join("komical_cache")
    }
}
