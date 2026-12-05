use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    pub base_url: String,
    pub find_path: String,
    pub create_path: String,
    pub find_username: String,
    pub find_password: String,
    pub create_username: String,
    pub create_password: String,
    pub timeout_secs: u64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:8042".into(),
            find_path: "/tools/find".into(),
            create_path: "/orthanc/tools/create-dicom".into(),
            find_username: String::new(),
            find_password: String::new(),
            create_username: String::new(),
            create_password: String::new(),
            timeout_secs: 120,
        }
    }
}

impl AppConfig {
    pub fn load() -> (Self, PathBuf, Option<String>) {
        let path = config_path();
        match Self::load_from(&path) {
            Ok(config) => (config, path, None),
            Err(err) => (Self::default(), path, Some(err.to_string())),
        }
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        let mut config: Self =
            toml::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
        if config.timeout_secs == 0 {
            config.timeout_secs = 1;
        }
        Ok(config)
    }

    pub fn save(&self) -> Result<PathBuf> {
        let path = config_path();
        self.save_to(&path)?;
        Ok(path)
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("create {}", parent.display()))?;
            }
        }
        let text = toml::to_string_pretty(self).context("serialize config")?;
        fs::write(path, text).with_context(|| format!("write {}", path.display()))?;
        Ok(())
    }
}

pub fn config_path() -> PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(resolve_config_path).clone()
}

pub fn log_path() -> PathBuf {
    config_path().with_file_name("dxapdfprocessor.log")
}

fn resolve_config_path() -> PathBuf {
    if let Some(path) = std::env::var_os("DXA_CONFIG") {
        return PathBuf::from(path);
    }
    if let Some(path) = exe_config_path() {
        if path.exists() || dir_is_writable(path.parent()) {
            return path;
        }
    }
    user_config_path()
}

fn exe_config_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("config.toml"))
}

fn user_config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("dxapdfprocessor").join("config.toml")
}

fn dir_is_writable(dir: Option<&Path>) -> bool {
    let Some(dir) = dir else {
        return false;
    };
    if !dir.exists() {
        return false;
    }
    let probe = dir.join(".dxa-write-probe");
    match fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_toml() {
        let dir = std::env::temp_dir().join(format!("dxa-config-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let config = AppConfig {
            base_url: "http://pacs.example".into(),
            find_path: "/tools/find".into(),
            create_path: "/orthanc/tools/create-dicom".into(),
            find_username: "finder".into(),
            find_password: "secret".into(),
            create_username: "writer".into(),
            create_password: "other".into(),
            timeout_secs: 30,
        };
        config.save_to(&path).unwrap();
        let loaded = AppConfig::load_from(&path).unwrap();
        assert_eq!(loaded, config);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_is_defaults() {
        let path = std::env::temp_dir().join(format!(
            "dxa-missing-{}-{}.toml",
            std::process::id(),
            "nope"
        ));
        let _ = fs::remove_file(&path);
        let loaded = AppConfig::load_from(&path).unwrap();
        assert_eq!(loaded, AppConfig::default());
        assert_eq!(loaded.find_path, "/tools/find");
        assert_eq!(loaded.create_path, "/orthanc/tools/create-dicom");
    }
}
