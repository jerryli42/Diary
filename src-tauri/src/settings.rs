//! 设置：数据目录、每日模板。

use crate::error::AppError;
use crate::storage;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Settings {
    #[serde(default)]
    pub root: Option<String>,
    #[serde(default)]
    pub template: String,
}

fn settings_path(app_data: &Path) -> PathBuf {
    app_data.join("settings.json")
}

/// 读不到或解析失败时返回默认值，不报错（见 api-contract：`get_settings`）。
pub fn load(app_data: &Path) -> Settings {
    fs::read_to_string(settings_path(app_data))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// 原子写：先建目录，再走 `storage::atomic_write`（临时文件 + rename）。
pub fn save(app_data: &Path, settings: &Settings) -> Result<(), AppError> {
    fs::create_dir_all(app_data)
        .map_err(|e| AppError::io(format!("创建数据目录 {} 失败: {e}", app_data.display())))?;
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| AppError::io(format!("序列化设置失败: {e}")))?;
    storage::atomic_write(&settings_path(app_data), &json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn temp_app_data(tag: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "diary-settings-{}-{}-{tag}",
            std::process::id(),
            SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn load_defaults_when_missing() {
        let dir = temp_app_data("missing");
        let s = load(&dir);
        assert!(s.root.is_none());
        assert_eq!(s.template, "");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_then_load_roundtrip() {
        let dir = temp_app_data("roundtrip");
        let s = Settings { root: Some("C:/journals".into()), template: "- ".into() };
        save(&dir, &s).unwrap();
        let loaded = load(&dir);
        assert_eq!(loaded.root, s.root);
        assert_eq!(loaded.template, s.template);
        // 不留临时文件
        let leftovers = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(leftovers, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_creates_missing_app_data_dir() {
        let dir = temp_app_data("create").join("nested");
        save(&dir, &Settings::default()).unwrap();
        assert!(dir.join("settings.json").is_file());
        let _ = fs::remove_dir_all(dir.parent().unwrap());
    }
}
