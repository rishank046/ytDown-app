use crate::models::{PlatformInfo, VideoInfo};
use serde::{Deserialize, Serialize};
use tauri::{
    plugin::{Builder as PluginBuilder, PluginHandle, TauriPlugin},
    AppHandle, Manager, Runtime,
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
    PluginBuilder::<R, ()>::new("ytdown")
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
    handle
        .run_mobile_plugin_async::<MessageResponse>("updateEngine", ())
        .await
        .map(|r| r.message)
        .map_err(|e| format!("Update failed: {e}"))
}

#[tauri::command]
pub async fn fetch_info<R: Runtime>(
    app: AppHandle<R>,
    url: String,
) -> Result<VideoInfo, String> {
    let handle = app.state::<MobilePlugin<R>>().0.clone();
    handle
        .run_mobile_plugin_async::<VideoInfo>("fetchInfo", FetchInfoArgs { url })
        .await
        .map_err(|e| format!("{e}"))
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
    handle
        .run_mobile_plugin_async::<PathResponse>(
            "startDownload",
            DownloadArgs {
                url,
                quality,
                ext: container,
            },
        )
        .await
        .map(|r| r.path)
        .map_err(|e| format!("{e}"))
}

#[tauri::command]
pub async fn cancel_download<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    let handle = app.state::<MobilePlugin<R>>().0.clone();
    handle
        .run_mobile_plugin_async::<serde_json::Value>("cancelDownload", ())
        .await
        .map(|_| ())
        .map_err(|e| format!("{e}"))
}

#[tauri::command]
pub fn open_downloads_folder() -> Result<(), String> {
    Ok(())
}
