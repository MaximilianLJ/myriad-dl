#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use myriad_core::history;
use myriad_core::{Job, Queue, Request, Source};
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
fn profiles() -> Vec<String> {
    myriad_core::session::profiles()
}

#[tauri::command]
fn session(mode: String, path: String) -> Result<(), String> {
    myriad_core::session::select(&mode, &path)
}

#[tauri::command]
fn theme(raw: Option<String>) -> Result<Option<myriad_core::theme::Theme>, String> {
    myriad_core::theme::theme(raw)
}

#[tauri::command]
fn backdrop(window: tauri::WebviewWindow, transparent: bool, dark: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        if transparent {
            let tint = if dark {
                (32, 32, 32, 180)
            } else {
                (245, 245, 245, 180)
            };
            window_vibrancy::apply_acrylic(&window, Some(tint))
        } else {
            window_vibrancy::clear_acrylic(&window)
        }
        .map_err(|_| "Windows backdrop unavailable.".to_string())?;
    }
    #[cfg(not(windows))]
    let _ = (window, transparent, dark);
    Ok(())
}

#[tauri::command]
fn history_list() -> Result<Vec<history::Entry>, String> {
    history::list()
}

#[tauri::command]
async fn preview(id: i64) -> Result<Option<Vec<u8>>, String> {
    tauri::async_runtime::spawn_blocking(move || history::preview(id))
        .await
        .map_err(|_| "Preview failed.".into())
}

#[tauri::command]
fn media(app: tauri::AppHandle, id: i64, reveal: bool) -> Result<(), String> {
    let path = history::path(id)?;
    if reveal {
        return app
            .opener()
            .reveal_item_in_dir(path)
            .map_err(|_| "Cannot reveal file.".into());
    }
    let player = history::setting("player");
    if !player.is_empty() && app.opener().open_path(&path, Some(player)).is_ok() {
        return Ok(());
    }
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|_| "Cannot open file.".into())
}

#[tauri::command]
fn player(value: Option<String>) -> Result<String, String> {
    if let Some(value) = value {
        if !value.is_empty() && !std::path::Path::new(&value).is_file() {
            return Err("Select an installed player.".into());
        }
        history::save_setting("player", &value)?;
    }
    Ok(history::setting("player"))
}

#[tauri::command]
async fn players() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(history::players)
        .await
        .map_err(|_| "Player scan interrupted.".into())
}

#[tauri::command]
async fn analyze(url: String) -> Result<Source, String> {
    tauri::async_runtime::spawn_blocking(move || myriad_core::analyze(&url))
        .await
        .map_err(|_| "Analysis interrupted.")?
}

#[tauri::command]
fn enqueue(queue: State<'_, Queue>, request: Request) -> Result<(), String> {
    queue.enqueue(request).map(|_| ())
}

#[tauri::command]
fn control(queue: State<'_, Queue>, action: String, id: i64) -> Result<(), String> {
    match action.as_str() {
        "cancel" => queue.cancel(id),
        "retry" => queue.retry(id),
        "clear" => queue.clear(),
        _ => Err("Invalid queue action.".into()),
    }
}

#[tauri::command]
fn jobs(queue: State<'_, Queue>) -> Result<Vec<Job>, String> {
    queue.list()
}

#[tauri::command]
async fn tools() -> Result<Vec<myriad_core::packages::Package>, String> {
    tauri::async_runtime::spawn_blocking(myriad_core::packages::registry)
        .await
        .map_err(|_| "Could not check installed tools.".into())
}

#[tauri::command]
async fn install(name: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || myriad_core::packages::install(&name))
        .await
        .map_err(|_| "Installation interrupted.")?
}

#[tauri::command]
fn upstream(app: tauri::AppHandle, name: String) -> Result<(), String> {
    let url = myriad_core::packages::repository(&name).ok_or("Unknown package.")?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "Could not open browser.".into())
}

fn main() {
    tauri::Builder::default()
        .manage(Queue::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![
            analyze,
            enqueue,
            jobs,
            tools,
            install,
            upstream,
            control,
            history_list,
            preview,
            media,
            player,
            players,
            profiles,
            session,
            theme,
            backdrop
        ])
        .build(tauri::generate_context!())
        .expect("Failed to start Myriad-DL")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<Queue>().shutdown();
            }
        });
}
