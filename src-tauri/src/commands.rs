//! Tauri 命令层：前端唯一能碰到的接口。

use crate::entry::{self, Entry};
use crate::settings::{self, Settings};
use crate::storage::{self, EntryInfo, SearchHit};
use std::path::PathBuf;
use tauri::Manager;

fn app_data(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| format!("无法定位应用数据目录: {e}"))
}

fn root_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let s = settings::load(&app_data(app)?);
    s.root
        .map(PathBuf::from)
        .ok_or_else(|| "尚未选择日记文件夹".to_string())
}

#[tauri::command]
pub fn get_settings(app: tauri::AppHandle) -> Result<Settings, String> {
    Ok(settings::load(&app_data(&app)?))
}

#[tauri::command]
pub fn set_root(app: tauri::AppHandle, root: String) -> Result<Settings, String> {
    let path = PathBuf::from(&root);
    if !path.is_dir() {
        return Err(format!("目录不存在: {root}"));
    }
    let data = app_data(&app)?;
    let mut s = settings::load(&data);
    s.root = Some(root);
    settings::save(&data, &s)?;
    Ok(s)
}

#[tauri::command]
pub fn set_template(app: tauri::AppHandle, template: String) -> Result<Settings, String> {
    let data = app_data(&app)?;
    let mut s = settings::load(&data);
    s.template = template;
    settings::save(&data, &s)?;
    Ok(s)
}

#[tauri::command]
pub fn list_entries(app: tauri::AppHandle) -> Result<Vec<EntryInfo>, String> {
    storage::list_entries(&root_dir(&app)?)
}

#[derive(serde::Serialize)]
pub struct EntryPayload {
    pub entry: Entry,
    #[serde(rename = "mtimeMs")]
    pub mtime_ms: u64,
}

#[tauri::command]
pub fn read_entry(app: tauri::AppHandle, date: String) -> Result<EntryPayload, String> {
    let root = root_dir(&app)?;
    let (entry, mtime) = storage::read_entry(&root, &date)?;
    Ok(EntryPayload { entry, mtime_ms: mtime })
}

#[tauri::command]
pub fn write_entry(
    app: tauri::AppHandle,
    date: String,
    blocks: Vec<entry::EditedBlock>,
) -> Result<u64, String> {
    let root = root_dir(&app)?;
    let data = app_data(&app)?;
    let path = root.join(format!("{}.md", date.replace('-', "_")));
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let parsed = entry::parse(&existing);
    let content = entry::render(&parsed, &blocks);
    storage::write_entry(&data, &root, &date, &content)
}

#[tauri::command]
pub fn search_entries(app: tauri::AppHandle, query: String) -> Result<Vec<SearchHit>, String> {
    storage::search(&root_dir(&app)?, &query)
}

#[tauri::command]
pub fn entry_exists(app: tauri::AppHandle, date: String) -> Result<bool, String> {
    let root = root_dir(&app)?;
    Ok(root.join(format!("{}.md", date.replace('-', "_"))).exists())
}
