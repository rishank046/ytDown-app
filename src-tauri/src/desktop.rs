use crate::models::{
    build_format_selector, parse_resolution, parse_video_info_json, validate_url, PlatformInfo,
    ProgressEvent, TargetQuality, VideoInfo,
};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::Notify;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct DownloadState {
    pub busy: AtomicBool,
    pub cancel_notify: Mutex<Option<Arc<Notify>>>,
}

impl Default for DownloadState {
    fn default() -> Self {
        Self {
            busy: AtomicBool::new(false),
            cancel_notify: Mutex::new(None),
        }
    }
}

#[allow(unused_variables)]
fn configure_command(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
}

fn app_bin_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).map_err(|e| format!("Failed to create bin dir: {e}"))?;
    Ok(bin)
}

fn exe_name(base: &str) -> String {
    if cfg!(target_os = "windows") {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

fn find_in_path_or_brew(name: &str) -> Option<PathBuf> {
    let target = exe_name(name);
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(&target);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if cfg!(target_os = "macos") {
        for dir in ["/opt/homebrew/bin", "/usr/local/bin"] {
            let candidate = Path::new(dir).join(&target);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

async fn download_to_file(url: &str, dest: &Path) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent("ytDown/1.0")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download failed ({url}): {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("HTTP {} while downloading {url}", resp.status()));
    }

    let tmp = dest.with_extension("tmp");
    let mut file = tokio::fs::File::create(&tmp)
        .await
        .map_err(|e| format!("Failed to create file: {e}"))?;

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Stream read error: {e}"))?
    {
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("File write error: {e}"))?;
    }
    file.flush()
        .await
        .map_err(|e| format!("Flush error: {e}"))?;
    drop(file);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(&tmp, perms)
            .map_err(|e| format!("Failed to set executable permission: {e}"))?;
    }

    tokio::fs::rename(&tmp, dest)
        .await
        .map_err(|e| format!("Failed to finalize binary: {e}"))?;
    Ok(())
}

async fn ensure_ytdlp(app: &AppHandle, force_update: bool) -> Result<PathBuf, String> {
    let bin_dir = app_bin_dir(app)?;
    let managed = bin_dir.join(exe_name("yt-dlp"));

    if !force_update {
        if managed.is_file() {
            return Ok(managed);
        }
        if let Some(sys) = find_in_path_or_brew("yt-dlp") {
            return Ok(sys);
        }
    }

    let asset = if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "yt-dlp_macos"
    } else {
        "yt-dlp"
    };

    let url = format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{asset}");
    let _ = app.emit(
        "download-progress",
        ProgressEvent {
            progress: 2.0,
            message: "Downloading yt-dlp engine...".to_string(),
        },
    );
    download_to_file(&url, &managed).await?;
    Ok(managed)
}

async fn ensure_ffmpeg_dir(app: &AppHandle) -> Result<Option<PathBuf>, String> {
    if let Some(sys) = find_in_path_or_brew("ffmpeg") {
        return Ok(sys.parent().map(Path::to_path_buf));
    }

    let bin_dir = app_bin_dir(app)?;
    let managed_ff = bin_dir.join(exe_name("ffmpeg"));
    if managed_ff.is_file() {
        return Ok(Some(bin_dir));
    }

    let _ = app.emit(
        "download-progress",
        ProgressEvent {
            progress: 4.0,
            message: "Installing ffmpeg (one-time setup)...".to_string(),
        },
    );

    #[cfg(target_os = "linux")]
    {
        let archive_name = if cfg!(target_arch = "aarch64") {
            "ffmpeg-master-latest-linuxarm64-gpl.tar.xz"
        } else {
            "ffmpeg-master-latest-linux64-gpl.tar.xz"
        };
        let url =
            format!("https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/{archive_name}");
        let archive_path = bin_dir.join("ffmpeg.tar.xz");
        if download_to_file(&url, &archive_path).await.is_ok() {
            let status = Command::new("tar")
                .args([
                    "-xf",
                    archive_path.to_str().unwrap_or_default(),
                    "--strip-components=2",
                    "-C",
                    bin_dir.to_str().unwrap_or_default(),
                    "--wildcards",
                    "*/bin/ffmpeg",
                    "*/bin/ffprobe",
                ])
                .status()
                .await;
            let _ = tokio::fs::remove_file(&archive_path).await;
            if status.map(|s| s.success()).unwrap_or(false) && managed_ff.is_file() {
                return Ok(Some(bin_dir));
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let url = "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip";
        let archive_path = bin_dir.join("ffmpeg.zip");
        if download_to_file(url, &archive_path).await.is_ok() {
            let extract_dir = bin_dir.join("ff_tmp");
            let ps_script = format!(
                "Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
                archive_path.display(),
                extract_dir.display()
            );
            let mut cmd = Command::new("powershell");
            cmd.args(["-NoProfile", "-Command", &ps_script]);
            configure_command(&mut cmd);
            let _ = cmd.status().await;
            let _ = tokio::fs::remove_file(&archive_path).await;

            if let Ok(entries) = std::fs::read_dir(&extract_dir) {
                for entry in entries.flatten() {
                    let sub_bin = entry.path().join("bin");
                    for exe in ["ffmpeg.exe", "ffprobe.exe"] {
                        let src = sub_bin.join(exe);
                        if src.is_file() {
                            let _ = std::fs::rename(&src, bin_dir.join(exe));
                        }
                    }
                }
            }
            let _ = std::fs::remove_dir_all(&extract_dir);
            if managed_ff.is_file() {
                return Ok(Some(bin_dir));
            }
        }
    }

    Ok(None)
}

fn js_runtime_flags() -> Vec<String> {
    let mut flags = Vec::new();
    for rt in ["node", "bun", "quickjs"] {
        if find_in_path_or_brew(rt).is_some() {
            flags.push("--js-runtimes".to_string());
            flags.push(rt.to_string());
        }
    }
    flags
}

fn downloads_dir() -> PathBuf {
    dirs::download_dir().unwrap_or_else(|| {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Downloads")
    })
}

fn parse_progress_line(line: &str) -> Option<(f64, String)> {
    if line.contains("[Merger]") || line.contains("[ExtractAudio]") {
        return Some((99.0, "Merging video & audio...".to_string()));
    }
    let idx = line.find("[download]")?;
    let rest = line[idx + "[download]".len()..].trim();
    let pct_idx = rest.find('%')?;
    let pct: f64 = rest[..pct_idx].trim().parse().ok()?;
    let detail = rest[pct_idx + 1..].trim();
    let msg = if detail.is_empty() {
        format!("Downloading... {pct:.1}%")
    } else {
        format!("Downloading {pct:.1}% ({detail})")
    };
    Some((pct.min(99.0), msg))
}

#[tauri::command]
pub fn get_platform_info() -> PlatformInfo {
    PlatformInfo {
        os: std::env::consts::OS.to_string(),
    }
}

#[tauri::command]
pub async fn update_engine(app: AppHandle) -> Result<String, String> {
    let path = ensure_ytdlp(&app, true).await?;
    Ok(format!("yt-dlp updated at {}", path.display()))
}

#[tauri::command]
pub async fn fetch_info(app: AppHandle, url: String) -> Result<VideoInfo, String> {
    let clean_url = validate_url(&url)?;
    let ytdlp = ensure_ytdlp(&app, false).await?;

    let mut cmd = Command::new(&ytdlp);
    cmd.args(["--dump-single-json", "--no-playlist", "--no-warnings"]);
    cmd.args(js_runtime_flags());
    cmd.args(["--", &clean_url]);
    configure_command(&mut cmd);

    let output = cmd
        .output()
        .await
        .map_err(|e| format!("Failed to run yt-dlp: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let msg = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("Failed to fetch video info.");
        return Err(msg.to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_video_info_json(&stdout)
}

#[tauri::command]
pub async fn start_download(
    app: AppHandle,
    state: State<'_, DownloadState>,
    url: String,
    quality: String,
    ext: Option<String>,
) -> Result<String, String> {
    let clean_url = validate_url(&url)?;
    let target_quality = parse_resolution(&quality)?;
    let container = match ext.as_deref() {
        Some("mkv") => "mkv",
        Some("webm") => "webm",
        _ => "mp4",
    };

    if state
        .busy
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("Another download is already running.".to_string());
    }

    let cancel = Arc::new(Notify::new());
    {
        let mut guard = state.cancel_notify.lock().map_err(|_| "State lock error")?;
        *guard = Some(cancel.clone());
    }

    let run_result = async {
        let ytdlp = ensure_ytdlp(&app, false).await?;
        let ffmpeg_dir = ensure_ffmpeg_dir(&app).await?;
        let out_dir = downloads_dir();
        std::fs::create_dir_all(&out_dir)
            .map_err(|e| format!("Failed to create Downloads folder: {e}"))?;

        let template = out_dir.join("%(title).120B.%(ext)s");
        let mut cmd = Command::new(&ytdlp);
        cmd.args(["--no-playlist", "--newline", "--progress", "-N", "4"]);
        cmd.args(js_runtime_flags());
        if let Some(ref ff) = ffmpeg_dir {
            cmd.args(["--ffmpeg-location", ff.to_str().unwrap_or_default()]);
        }
        cmd.args(["-o", template.to_str().unwrap_or_default()]);

        match target_quality {
            TargetQuality::Audio(fmt) => {
                cmd.args(["-f", "bestaudio/best", "-x", "--audio-format", &fmt]);
            }
            TargetQuality::Best => {
                let selector = build_format_selector(None, container);
                cmd.args(["-f", &selector, "--merge-output-format", container]);
            }
            TargetQuality::Height(h) => {
                let selector = build_format_selector(Some(h), container);
                cmd.args(["-f", &selector, "--merge-output-format", container]);
            }
        }
        cmd.args(["--", &clean_url]);
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        configure_command(&mut cmd);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start yt-dlp: {e}"))?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let app_clone = app.clone();
        let out_task = tokio::spawn(async move {
            let mut last_lines: Vec<String> = Vec::new();
            if let Some(out) = stdout {
                let mut lines = BufReader::new(out).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let trimmed = line.trim().to_string();
                    if !trimmed.is_empty() {
                        if let Some((pct, msg)) = parse_progress_line(&trimmed) {
                            let _ = app_clone.emit(
                                "download-progress",
                                ProgressEvent {
                                    progress: pct,
                                    message: msg,
                                },
                            );
                        }
                        last_lines.push(trimmed);
                        if last_lines.len() > 12 {
                            last_lines.remove(0);
                        }
                    }
                }
            }
            last_lines
        });

        let err_task = tokio::spawn(async move {
            let mut err_lines: Vec<String> = Vec::new();
            if let Some(err) = stderr {
                let mut lines = BufReader::new(err).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let trimmed = line.trim().to_string();
                    if !trimmed.is_empty() {
                        err_lines.push(trimmed);
                        if err_lines.len() > 12 {
                            err_lines.remove(0);
                        }
                    }
                }
            }
            err_lines
        });

        let status = tokio::select! {
            res = child.wait() => res.map_err(|e| format!("Process error: {e}"))?,
            _ = cancel.notified() => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Err("Download cancelled.".to_string());
            }
        };

        let out_lines = out_task.await.unwrap_or_default();
        let err_lines = err_task.await.unwrap_or_default();

        if !status.success() {
            let err_msg = err_lines
                .iter()
                .rev()
                .chain(out_lines.iter().rev())
                .find(|l| l.contains("ERROR:"))
                .or_else(|| err_lines.last())
                .or_else(|| out_lines.last())
                .cloned()
                .unwrap_or_else(|| "yt-dlp failed.".to_string());
            return Err(err_msg);
        }

        Ok(out_dir.display().to_string())
    }
    .await;

    state.busy.store(false, Ordering::SeqCst);
    if let Ok(mut guard) = state.cancel_notify.lock() {
        *guard = None;
    }

    run_result
}

#[tauri::command]
pub fn cancel_download(state: State<'_, DownloadState>) -> Result<(), String> {
    let guard = state.cancel_notify.lock().map_err(|_| "State lock error")?;
    if let Some(ref notify) = *guard {
        notify.notify_waiters();
    }
    Ok(())
}

#[tauri::command]
pub fn open_downloads_folder() -> Result<(), String> {
    let dir = downloads_dir();
    #[cfg(target_os = "linux")]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&dir);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(&dir);
        c
    };
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("explorer");
        c.arg(&dir);
        c
    };
    cmd.spawn()
        .map_err(|e| format!("Could not open Downloads folder: {e}"))?;
    Ok(())
}
