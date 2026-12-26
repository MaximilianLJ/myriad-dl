#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use myriad_core::{Job, Queue, Request, Source};
use tauri::State;

#[tauri::command]
async fn analyze(url: String) -> Result<Source, String> {
    tauri::async_runtime::spawn_blocking(move || myriad_core::analyze(&url))
        .await
        .map_err(|_| "Analysis interrupted.")?
}

#[tauri::command]
fn enqueue(queue: State<'_, Queue>, request: Request) -> Result<(), String> {
    queue.enqueue(request)
}

#[tauri::command]
fn jobs(queue: State<'_, Queue>) -> Vec<Job> {
    queue.list()
}

#[tauri::command]
async fn tools() -> Result<Vec<Option<String>>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        ["yt-dlp", "gallery-dl", "ffmpeg"]
            .map(myriad_core::packages::version)
            .to_vec()
    })
    .await
    .map_err(|_| "Could not check installed tools.".into())
}

#[tauri::command]
async fn install(name: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || myriad_core::packages::install(&name))
        .await
        .map_err(|_| "Installation interrupted.")?
}

fn main() {
    tauri::Builder::default()
        .manage(Queue::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            analyze, enqueue, jobs, tools, install
        ])
        .run(tauri::generate_context!())
        .expect("Failed to start Myriad-DL");
}
