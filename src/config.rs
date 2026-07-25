use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const CONFIG_FILENAME: &str = "komical.toml";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KomicalConfig {
    /// Base directory for downloads and database (default: ".")
    pub base_path: String,
    /// Whether to slice tall images to fit terminal width (default: true)
    pub fit_to_width: bool,
    /// Delay in ms between API requests to avoid rate limiting (default: 50)
    pub throttle_ms: u64,
    /// Number of pages to preload ahead of current page (default: 5)
    pub preload_ahead: usize,
}

impl Default for KomicalConfig {
    fn default() -> Self {
        Self {
            base_path: ".".to_string(),
            fit_to_width: true,
            throttle_ms: 10,
            preload_ahead: 5,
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
        // If no config file exists, create one with defaults
        let default = Self::default();
        let _ = default.save();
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
}
