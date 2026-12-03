use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualityOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoInfo {
    pub title: String,
    pub channel: String,
    pub duration: String,
    pub thumbnail: String,
    pub qualities: Vec<QualityOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressEvent {
    pub progress: f64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformInfo {
    pub os: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TargetQuality {
    Best,
    Audio(String),
    Height(u32),
}

pub fn validate_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return Err("Please enter a valid http:// or https:// URL.".to_string());
    }
    if trimmed.contains('\n') || trimmed.contains('\r') {
        return Err("URL contains invalid characters.".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn parse_resolution(value: &str) -> Result<TargetQuality, String> {
    let norm = value.trim().to_ascii_lowercase();
    if norm.is_empty() {
        return Err("Quality cannot be empty.".to_string());
    }
    match norm.as_str() {
        "best" | "max" | "highest" => return Ok(TargetQuality::Best),
        "audio" | "mp3" => return Ok(TargetQuality::Audio("mp3".to_string())),
        "m4a" | "opus" | "wav" | "flac" => return Ok(TargetQuality::Audio(norm)),
        "8k" => return Ok(TargetQuality::Height(4320)),
        "4k" | "uhd" => return Ok(TargetQuality::Height(2160)),
        "2k" | "qhd" => return Ok(TargetQuality::Height(1440)),
        "fhd" => return Ok(TargetQuality::Height(1080)),
        "hd" => return Ok(TargetQuality::Height(720)),
        "sd" => return Ok(TargetQuality::Height(480)),
        _ => {}
    }

    let digits = norm.strip_suffix('p').unwrap_or(&norm);
    if let Ok(h) = digits.parse::<u32>() {
        if h > 0 {
            return Ok(TargetQuality::Height(h));
        }
    }
    Err(format!("Invalid quality value: {value}"))
}

pub fn build_format_selector(height: Option<u32>, ext: &str) -> String {
    match height {
        None => {
            if ext == "mp4" {
                "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio[ext=m4a]/bestvideo+bestaudio/best".to_string()
            } else {
                "bestvideo+bestaudio/best".to_string()
            }
        }
        Some(h) => {
            if ext == "mp4" {
                format!(
                    "bestvideo[height={h}][ext=mp4]+bestaudio[ext=m4a]/\
                     bestvideo[height={h}]+bestaudio[ext=m4a]/\
                     bestvideo[height={h}]+bestaudio/\
                     bestvideo[height<={h}][ext=mp4]+bestaudio[ext=m4a]/\
                     bestvideo[height<={h}]+bestaudio[ext=m4a]/\
                     bestvideo[height<={h}]+bestaudio/\
                     best[height<={h}]/best"
                )
            } else {
                format!(
                    "bestvideo[height={h}]+bestaudio/\
                     bestvideo[height<={h}]+bestaudio/\
                     best[height<={h}]/best"
                )
            }
        }
    }
}

pub fn format_duration(seconds_opt: Option<f64>) -> String {
    let Some(secs) = seconds_opt else {
        return String::new();
    };
    if secs <= 0.0 {
        return String::new();
    }
    let total = secs as u64;
    let hrs = total / 3600;
    let mins = (total % 3600) / 60;
    let rem = total % 60;
    if hrs > 0 {
        format!("{hrs}:{mins:02}:{rem:02}")
    } else {
        format!("{mins}:{rem:02}")
    }
}

pub fn parse_video_info_json(json_str: &str) -> Result<VideoInfo, String> {
    let info: Value =
        serde_json::from_str(json_str).map_err(|e| format!("Invalid metadata JSON: {e}"))?;

    let title = info
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Untitled Video")
        .to_string();

    let channel = info
        .get("uploader")
        .or_else(|| info.get("channel"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let duration = format_duration(info.get("duration").and_then(|v| v.as_f64()));

    let mut thumbnail = info
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .filter(|s| s.starts_with("http"))
        .unwrap_or("")
        .to_string();

    if thumbnail.is_empty() {
        if let Some(arr) = info.get("thumbnails").and_then(|v| v.as_array()) {
            for item in arr.iter().rev() {
                if let Some(u) = item.get("url").and_then(|v| v.as_str()) {
                    if u.starts_with("http") {
                        thumbnail = u.to_string();
                        break;
                    }
                }
            }
        }
    }

    let mut by_height: BTreeMap<u32, u32> = BTreeMap::new();
    if let Some(formats) = info.get("formats").and_then(|v| v.as_array()) {
        for fmt in formats {
            let vcodec = fmt.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none");
            if vcodec == "none" {
                continue;
            }
            if let Some(h) = fmt.get("height").and_then(|v| v.as_u64()) {
                let h32 = h as u32;
                if h32 >= 144 {
                    let fps = fmt.get("fps").and_then(|v| v.as_f64()).unwrap_or(0.0) as u32;
                    let entry = by_height.entry(h32).or_insert(0);
                    if fps > *entry {
                        *entry = fps;
                    }
                }
            }
        }
    }

    let mut qualities: Vec<QualityOption> = by_height
        .into_iter()
        .rev()
        .map(|(h, fps)| {
            let mut label = match h {
                2160 => "2160p (4K)".to_string(),
                1440 => "1440p (2K)".to_string(),
                _ => format!("{h}p"),
            };
            if fps > 30 {
                label = format!("{label} · {fps}fps");
            }
            QualityOption {
                value: format!("{h}p"),
                label,
            }
        })
        .collect();

    if qualities.is_empty() {
        qualities.push(QualityOption {
            value: "best".to_string(),
            label: "Best Available".to_string(),
        });
    }
    qualities.push(QualityOption {
        value: "audio".to_string(),
        label: "Audio Only (MP3)".to_string(),
    });

    Ok(VideoInfo {
        title,
        channel,
        duration,
        thumbnail,
        qualities,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_url() {
        assert_eq!(
            validate_url("  https://youtu.be/abc  ").unwrap(),
            "https://youtu.be/abc"
        );
        assert!(validate_url("file:///etc/passwd").is_err());
        assert!(validate_url("--help").is_err());
    }

    #[test]
    fn test_parse_resolution() {
        assert_eq!(parse_resolution("1080p").unwrap(), TargetQuality::Height(1080));
        assert_eq!(parse_resolution("4k").unwrap(), TargetQuality::Height(2160));
        assert_eq!(
            parse_resolution("audio").unwrap(),
            TargetQuality::Audio("mp3".to_string())
        );
        assert_eq!(parse_resolution("best").unwrap(), TargetQuality::Best);
        assert!(parse_resolution("0p").is_err());
    }

    #[test]
    fn test_parse_video_info_json() {
        let raw = r#"{
            "title": "Demo Video",
            "uploader": "Demo Channel",
            "duration": 125,
            "thumbnail": "https://i.ytimg.com/vi/xyz/maxresdefault.jpg",
            "formats": [
                {"vcodec": "none", "height": null},
                {"vcodec": "avc1", "height": 720, "fps": 30},
                {"vcodec": "vp9", "height": 1080, "fps": 60},
                {"vcodec": "vp9", "height": 2160, "fps": 60}
            ]
        }"#;
        let parsed = parse_video_info_json(raw).unwrap();
        assert_eq!(parsed.title, "Demo Video");
        assert_eq!(parsed.duration, "2:05");
        let vals: Vec<&str> = parsed.qualities.iter().map(|q| q.value.as_str()).collect();
        assert_eq!(vals, vec!["2160p", "1080p", "720p", "audio"]);
    }
}
