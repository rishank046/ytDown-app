use crate::models::{PlatformInfo, VideoInfo};
use serde::{Deserialize, Serialize};
use tauri::{
    plugin::{Builder as PluginBuilder, PluginHandle, TauriPlugin},
    AppHandle, Manager, Runtime, State,
};

pub struct MobilePlugin<R: Runtime>(pub PluginHandle<R>);

#[derive(Serialize)]
struct FetchInfoArgs {
    url: String,
}

#[derive(Serialize)]
struct DownloadArgs {
    url: String,
    quality: String,
    ext: String,
}

#[derive(Deserialize)]
struct PathResponse {
    path: String,
}

#[derive(Deserialize)]
struct MessageResponse {
    message: String,
}

pub fn init_plugin<R: Runtime>() -> TauriPlugin<R> {
    PluginBuilder::new("ytdown")
        .setup(|app, api| {
            let handle = api.register_android_plugin("com.ytdown.downloader", "YtDownPlugin")?;
            app.manage(MobilePlugin(handle));
            Ok(())
        })
        .build()
}

#[tauri::command]
pub fn get_platform_info() -> PlatformInfo {
    PlatformInfo {
        os: "android".to_string(),
    }
}

#[tauri::command]
pub async fn update_engine<R: Runtime>(
    app: AppHandle<R>,
) -> Result<String, String> {
    let handle = app.state::<MobilePlugin<R>>().0.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        handle
            .run_mobile_plugin::<MessageResponse>("updateEngine", ())
            .map(|r| r.message)
            .map_err(|e| format!("Update failed: {e}"))
    })
    .await
    .map_err(|e| format!("Task error: {e}"))??;
    Ok(res)
}

#[tauri::command]
pub async fn fetch_info<R: Runtime>(
    app: AppHandle<R>,
    url: String,
) -> Result<VideoInfo, String> {
    let handle = app.state::<MobilePlugin<R>>().0.clone();
    let info = tauri::async_runtime::spawn_blocking(move || {
        handle
            .run_mobile_plugin::<VideoInfo>("fetchInfo", FetchInfoArgs { url })
            .map_err(|e| format!("{e}"))
    })
    .await
    .map_err(|e| format!("Task error: {e}"))??;
    Ok(info)
}

#[tauri::command]
pub async fn start_download<R: Runtime>(
    app: AppHandle<R>,
    url: String,
    quality: String,
    ext: Option<String>,
) -> Result<String, String> {
    let handle = app.state::<MobilePlugin<R>>().0.clone();
    let container = ext.unwrap_or_else(|| "mp4".to_string());
    let path = tauri::async_runtime::spawn_blocking(move || {
        handle
            .run_mobile_plugin::<PathResponse>(
                "startDownload",
                DownloadArgs {
                    url,
                    quality,
                    ext: container,
                },
            )
            .map(|r| r.path)
            .map_err(|e| format!("{e}"))
    })
    .await
    .map_err(|e| format!("Task error: {e}"))??;
    Ok(path)
}

#[tauri::command]
pub fn cancel_download<R: Runtime>(state: State<'_, MobilePlugin<R>>) -> Result<(), String> {
    state
        .0
        .run_mobile_plugin::<serde_json::Value>("cancelDownload", ())
        .map(|_| ())
        .map_err(|e| format!("{e}"))
}

#[tauri::command]
pub fn open_downloads_folder() -> Result<(), String> {
    Ok(())
}
