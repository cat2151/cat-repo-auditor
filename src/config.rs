use anyhow::{Context, Result};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

const TEMPLATE: &str = r#"# gh-tui configuration
# GitHub owner (user or org) to list repositories for
owner = "your-github-username"

# Local base directory where repositories are cloned
local_base_dir = "C:\\Users\\<user>\\repos"

# Working directory when launching apps via x key.
# Defaults to Windows user Desktop if not specified.
# app_run_dir = "C:\\Users\\<user>\\Desktop"

# Automatically pull pullable repos on refresh (default: false)
auto_pull = false

# Automatically run x-key equivalent update for cargo-old repos on refresh (default: false)
auto_update = false
"#;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub owner: String,
    pub local_base_dir: String,
    #[serde(default)]
    pub app_run_dir: Option<String>,
    #[serde(default)]
    pub auto_pull: bool,
    #[serde(default)]
    pub auto_update: bool,
}

impl Config {
    /// Returns the platform config file path:
    /// Windows: %LOCALAPPDATA%\gh-tui\config.toml
    /// Other:   ~/.config/gh-tui/config.toml
    pub fn config_path() -> PathBuf {
        #[cfg(target_os = "windows")]
        {
            let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| {
                std::env::var("USERPROFILE")
                    .map(|p| format!("{p}\\AppData\\Local"))
                    .unwrap_or_else(|_| String::from("."))
            });
            PathBuf::from(base)
                .join("cat-repo-auditor")
                .join("config.toml")
        }
        #[cfg(not(target_os = "windows"))]
        {
            let base = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| {
                std::env::var("HOME")
                    .map(|h| format!("{h}/.config"))
                    .unwrap_or_else(|_| String::from("."))
            });
            PathBuf::from(base)
                .join("cat-repo-auditor")
                .join("config.toml")
        }
    }

    /// Returns the history file path next to config.toml
    pub fn history_path() -> PathBuf {
        Self::config_path().with_file_name("history.json")
    }

    pub(crate) fn log_path_from_config_dir(config_dir: &Path) -> PathBuf {
        config_dir.join("logs").join("log.txt")
    }

    pub(crate) fn cargo_check_after_auto_update_log_path_from_config_dir(
        config_dir: &Path,
    ) -> PathBuf {
        config_dir
            .join("logs")
            .join("cargo_check_after_auto_update.log")
    }

    /// Returns the unified log file path under logs/log.txt.
    pub fn log_path() -> PathBuf {
        Self::config_path()
            .parent()
            .map(Self::log_path_from_config_dir)
            .unwrap_or_else(|| PathBuf::from("logs/log.txt"))
    }

    /// Returns the auto-update cargo recheck log file path under
    /// logs/cargo_check_after_auto_update.log.
    pub fn cargo_check_after_auto_update_log_path() -> PathBuf {
        Self::config_path()
            .parent()
            .map(Self::cargo_check_after_auto_update_log_path_from_config_dir)
            .unwrap_or_else(|| PathBuf::from("logs/cargo_check_after_auto_update.log"))
    }

    /// Load config from platform config dir.
    /// If file doesn't exist, create it from template and return an error
    /// instructing the user to edit it.
    pub fn load() -> Result<Self> {
        let path = Self::config_path();

        if !path.exists() {
            // Create parent dirs
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).with_context(|| {
                    format!("Failed to create config dir: {}", parent.display())
                })?;
            }
            fs::write(&path, TEMPLATE)
                .with_context(|| format!("Failed to write template config: {}", path.display()))?;
            anyhow::bail!(
                "Config created at {}\nPlease edit it and run gh-tui again.",
                path.display()
            );
        }

        let content = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read config: {}", path.display()))?;
        let config: Config = toml::from_str(&content)
            .with_context(|| format!("Failed to parse config: {}", path.display()))?;
        Ok(config)
    }

    /// Resolve effective app_run_dir.
    /// Priority: config value → %USERPROFILE%\Desktop → "."
    pub fn resolved_app_run_dir(&self) -> String {
        if let Some(ref d) = self.app_run_dir {
            if !d.is_empty() {
                return d.clone();
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let desktop = format!("{profile}\\Desktop");
            if std::path::Path::new(&desktop).exists() {
                return desktop;
            }
        }
        if let (Ok(drive), Ok(path)) = (std::env::var("HOMEDRIVE"), std::env::var("HOMEPATH")) {
            let desktop = format!("{drive}{path}\\Desktop");
            if std::path::Path::new(&desktop).exists() {
                return desktop;
            }
        }
        String::from(".")
    }
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
