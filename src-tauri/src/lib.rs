pub mod commands;
pub mod entry;
pub mod settings;
pub mod storage;

/// Tauri 在 Windows 上默认把 WebView2 的用户数据放在
/// `%LOCALAPPDATA%\<identifier>\EBWebView`。某些环境下这个父目录不会被自动创建，
/// 导致窗口创建时返回 `Access is denied (os error 5)`。
///
/// 这段必须在 `Builder::run` **之前**执行：Tauri 的 setup 钩子在窗口创建之后才调用，
/// 放在那里就来不及了。
fn ensure_webview_dir() {
    #[cfg(target_os = "windows")]
    {
        // 与 tauri.conf.json 的 identifier 保持一致。
        // Tauri 把 app_local_data_dir（即 %LOCALAPPDATA%\<identifier>）整个交给 WebView2 当
        // data_directory，WebView2 再在其中创建 EBWebView。所以这里建的是外层目录。
        const IDENTIFIER: &str = "com.diary.app";
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let dir = std::path::PathBuf::from(local).join(IDENTIFIER);
            if let Err(e) = std::fs::create_dir_all(&dir) {
                eprintln!("创建 WebView2 数据目录失败 ({}): {e}", dir.display());
            }
        } else {
            eprintln!("LOCALAPPDATA 未设置，无法预创建 WebView2 数据目录");
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    ensure_webview_dir();

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_root,
            commands::set_template,
            commands::list_entries,
            commands::read_entry,
            commands::write_entry,
            commands::search_entries,
            commands::entry_exists,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
