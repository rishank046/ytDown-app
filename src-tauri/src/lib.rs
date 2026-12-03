mod models;

#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(target_os = "android")]
mod mobile;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();

    #[cfg(not(target_os = "android"))]
    let builder = builder
        .manage(desktop::DownloadState::default())
        .invoke_handler(tauri::generate_handler![
            desktop::get_platform_info,
            desktop::update_engine,
            desktop::fetch_info,
            desktop::start_download,
            desktop::cancel_download,
            desktop::open_downloads_folder,
        ]);

    #[cfg(target_os = "android")]
    let builder = builder
        .plugin(mobile::init_plugin())
        .invoke_handler(tauri::generate_handler![
            mobile::get_platform_info,
            mobile::update_engine,
            mobile::fetch_info,
            mobile::start_download,
            mobile::cancel_download,
            mobile::open_downloads_folder,
        ]);

    builder
        .run(tauri::generate_context!())
        .expect("error while running ytDown application");
}
