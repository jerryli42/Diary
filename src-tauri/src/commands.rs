//! Tauri 命令层：前端唯一能碰到的接口。命令名/参数/返回结构见 docs/api-contract.md。

use crate::entry::{self, Entry};
use crate::error::AppError;
use crate::settings::{self, Settings};
use crate::storage::{self, EntryInfo, SearchHit};
use std::path::PathBuf;
use tauri::Manager;

fn app_data(app: &tauri::AppHandle) -> Result<PathBuf, AppError> {
    app.path()
        .app_data_dir()
        .map_err(|e| AppError::io(format!("无法定位应用数据目录: {e}")))
}

fn root_dir(app: &tauri::AppHandle) -> Result<PathBuf, AppError> {
    settings::load(&app_data(app)?)
        .root
        .map(PathBuf::from)
        .ok_or_else(AppError::no_root)
}

#[tauri::command]
pub fn get_settings(app: tauri::AppHandle) -> Result<Settings, AppError> {
    Ok(settings::load(&app_data(&app)?))
}

#[tauri::command]
pub fn set_root(app: tauri::AppHandle, root: String) -> Result<Settings, AppError> {
    let path = PathBuf::from(&root);
    if !path.is_dir() {
        return Err(AppError::invalid(format!("目录不存在: {root}")));
    }
    let data = app_data(&app)?;
    let mut s = settings::load(&data);
    s.root = Some(root);
    settings::save(&data, &s)?;
    Ok(s)
}

#[tauri::command]
pub fn set_template(app: tauri::AppHandle, template: String) -> Result<Settings, AppError> {
    let data = app_data(&app)?;
    let mut s = settings::load(&data);
    s.template = template;
    settings::save(&data, &s)?;
    Ok(s)
}

#[tauri::command]
pub fn list_entries(app: tauri::AppHandle) -> Result<Vec<EntryInfo>, AppError> {
    storage::list_entries(&root_dir(&app)?)
}

#[derive(serde::Serialize)]
pub struct EntryPayload {
    pub entry: Entry,
    pub rev: String,
    pub exists: bool,
}

#[tauri::command]
pub fn read_entry(app: tauri::AppHandle, date: String) -> Result<EntryPayload, AppError> {
    let root = root_dir(&app)?;
    let r = storage::read_entry(&root, &date)?;
    Ok(EntryPayload { entry: r.entry, rev: r.rev, exists: r.exists })
}

#[derive(serde::Serialize)]
pub struct WriteResult {
    pub rev: String,
}

/// Tauri 2 默认把 JS 的 camelCase 参数映射到 snake_case 形参，
/// 所以 `base_rev` 对应前端传的 `baseRev`，无需额外 rename 属性。
#[tauri::command]
pub fn write_entry(
    app: tauri::AppHandle,
    date: String,
    blocks: Vec<entry::EditedBlock>,
    base_rev: String,
    force: bool,
) -> Result<WriteResult, AppError> {
    let root = root_dir(&app)?;
    let data = app_data(&app)?;
    let rev = storage::save_entry(&data, &root, &date, &blocks, &base_rev, force)?;
    Ok(WriteResult { rev })
}

#[tauri::command]
pub fn search_entries(app: tauri::AppHandle, query: String) -> Result<Vec<SearchHit>, AppError> {
    storage::search(&root_dir(&app)?, &query)
}
