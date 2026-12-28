#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use myriad_core::{
    history,
    planner::{Plan, Planner},
};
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
fn preference(key: String, value: Option<String>) -> Result<String, String> {
    match key.as_str() {
        "format"
            if value.as_deref().is_none_or(|v| {
                matches!(
                    v,
                    "" | "MP3" | "M4A" | "MP4" | "WebM" | "MKV" | "FLAC" | "WAV" | "Opus"
                )
            }) => {}
        "gpu" | "warning" | "app_folder"
            if value.as_deref().is_none_or(|v| matches!(v, "on" | "off")) => {}
        "quality"
            if value.as_deref().is_none_or(|v| {
                matches!(
                    v,
                    "0" | "144" | "240" | "360" | "480" | "720" | "1080" | "1440" | "2160"
                )
            }) => {}
        "speed"
            if value
                .as_deref()
                .is_none_or(|v| v.parse::<u32>().is_ok_and(|n| n <= 1_000_000)) => {}
        _ => return Err("Invalid preference.".into()),
    }
    if let Some(value) = value {
        history::save_setting(&key, &value)?;
    }
    Ok(history::setting(&key))
}

#[tauri::command]
fn history_remove(id: Option<i64>, file: Option<String>) -> Result<(), String> {
    history::remove(id, file)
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
    #[cfg(windows)]
    if let Some(id) = player.strip_prefix("shell:AppsFolder\\") {
        use windows::{
            core::{w, HSTRING},
            Win32::{
                System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER},
                UI::Shell::*,
            },
        };
        // Tauri initializes COM on the Windows UI thread.
        let result = unsafe {
            (|| -> windows::core::Result<()> {
                let manager: IApplicationActivationManager =
                    CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
                let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(&path), None)?;
                let items: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item)?;
                manager.ActivateForFile(&HSTRING::from(id), &items, w!("open"))?;
                Ok(())
            })()
        };
        return result.map_err(|_| "Screenbox could not open this file.".into());
    }
    if !player.is_empty() && app.opener().open_path(&path, Some(player)).is_ok() {
        return Ok(());
    }
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|_| "Cannot open file.".into())
}

fn is_store_player(value: &str) -> bool {
    #[cfg(windows)]
    if value.starts_with("shell:AppsFolder\\") {
        return history::screenbox().as_deref() == Some(value);
    }
    false
}

#[tauri::command]
fn player(value: Option<String>) -> Result<String, String> {
    if let Some(value) = value {
        if !value.is_empty() && !std::path::Path::new(&value).is_file() && !is_store_player(&value)
        {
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
async fn plan(
    planner: State<'_, std::sync::Arc<Planner>>,
    id: u32,
    request: Request,
    progress: tauri::ipc::Channel<Plan>,
) -> Result<Plan, String> {
    let planner = planner.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        planner.scan(id, request, |update| {
            let _ = progress.send(update);
        })
    })
    .await
    .map_err(|_| "Discovery interrupted.")?
}

#[tauri::command]
fn stop_plan(planner: State<'_, std::sync::Arc<Planner>>, id: u32) {
    planner.cancel(id);
}

#[tauri::command]
fn plan_total(id: i64, total: usize) -> Result<(), String> {
    Queue::plan_total(id, total)
}

#[tauri::command]
fn enqueue(queue: State<'_, Queue>, request: Request) -> Result<i64, String> {
    queue.enqueue(request)
}

#[tauri::command]
fn control(queue: State<'_, Queue>, action: String, id: i64) -> Result<(), String> {
    match action.as_str() {
        "cancel" => queue.cancel(id),
        "retry" => queue.retry(id),
        "clear" => queue.clear(),
        "remove" if id > 0 => queue.remove(id),
        "clear_queue" => queue.remove(0),
        _ => Err("Invalid queue action.".into()),
    }
}

#[tauri::command]
fn jobs(queue: State<'_, Queue>) -> Result<Vec<Job>, String> {
    queue.list()
}

#[tauri::command]
async fn tools(updates: bool) -> Result<Vec<myriad_core::packages::Package>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let list = myriad_core::packages::registry();
        if updates {
            myriad_core::packages::check_updates(list)
        } else {
            list
        }
    })
    .await
    .map_err(|_| "Could not check installed tools.".into())
}

#[tauri::command]
fn installed() -> bool {
    cfg!(all(windows, target_arch = "x86_64"))
        && std::env::current_exe().is_ok_and(|exe| exe.with_file_name("uninstall.exe").is_file())
}

#[tauri::command]
async fn app_update(
    app: tauri::AppHandle,
    queue: State<'_, Queue>,
    install: Option<String>,
) -> Result<Option<String>, String> {
    if install.is_some()
        && queue
            .list()?
            .iter()
            .any(|j| matches!(j.status.as_str(), "Downloading" | "Queued"))
    {
        return Err("Finish active downloads before updating.".into());
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        let restart = install.is_some();
        let release = tauri::async_runtime::spawn_blocking(move || {
            myriad_core::packages::app_update(install)
        })
        .await
        .map_err(|_| "Update interrupted.")??;
        if restart && release.is_some() {
            app.exit(0);
        }
        Ok(release)
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        let _ = app;
        Err("Use the release page for this platform.".into())
    }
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
    #[cfg(windows)]
    if let Some(action) = std::env::args().nth(1) {
        if action == "--missing-tools" {
            let mut missing = 0;
            for (index, package) in myriad_core::packages::registry().iter().skip(3).enumerate() {
                if package.version.is_none() {
                    missing |= 1 << index;
                }
            }
            std::process::exit(missing);
        }
        if action == "--install-missing" {
            let name = std::env::args().nth(2).unwrap_or_default();
            if let Some(package) = myriad_core::packages::registry()
                .into_iter()
                .skip(3)
                .find(|p| p.name_key == name)
            {
                if package.version.is_some() || myriad_core::packages::install(&name).is_ok() {
                    std::process::exit(0);
                }
            }
            std::process::exit(1);
        }
    }
    tauri::Builder::default()
        .manage(Queue::default())
        .manage(std::sync::Arc::new(Planner::default()))
        .setup(|app| {
            let config = &app.config().app.windows[0];
            let builder = tauri::WebviewWindowBuilder::from_config(app, config)?;
            #[cfg(windows)]
            let builder = if history::setting("gpu") == "off" {
                builder.additional_browser_args("--disable-gpu")
            } else {
                builder
            };
            builder.build()?;
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![
            analyze,
            plan,
            stop_plan,
            plan_total,
            preference,
            history_remove,
            enqueue,
            jobs,
            tools,
            install,
            installed,
            app_update,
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
