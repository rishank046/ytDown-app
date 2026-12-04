<div align="center">

# 🎬 ytDown

**One codebase. Four platforms. Zero bloated web wrappers.**

[![Build All Platforms](https://github.com/YOUR_USERNAME/YOUR_REPO/actions/workflows/build.yml/badge.svg)](https://github.com/YOUR_USERNAME/YOUR_REPO/actions/workflows/build.yml)
![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8D8?logo=tauri&logoColor=white)
![Platforms](https://img.shields.io/badge/Platforms-Linux%20%7C%20Windows%20%7C%20macOS%20%7C%20Android-blueviolet)

A fast, lightweight desktop & mobile YouTube downloader built with **Tauri v2**. Paste a link, preview the thumbnail, pick your exact quality, and watch it download with live progress—powered by an automatic local engine setup.

[⬇️ Download Latest Release](https://github.com/YOUR_USERNAME/YOUR_REPO/releases/latest) • [🚀 Trigger a Build](https://github.com/YOUR_USERNAME/YOUR_REPO/actions/workflows/build.yml) • [🐛 Report an Issue](https://github.com/YOUR_USERNAME/YOUR_REPO/issues)

</div>

---

### ✨ Core Features

* 🖼️ **Instant Preview:** Fetches video thumbnails and metadata before you commit to a download.
* 🎚️ **Per-Video Quality Picker:** Grab crisp 4K video, lightweight 720p, or audio-only streams per link.
* ⚡ **Live Progress Tracking:** Real-time download speeds, ETA, and progress feedback.
* ⚙️ **Zero-Config Engine:** Automatically configures the local extraction engine on first launch.

---

### 🧠 How It Works (Interactive Diagram)

> *Tip: Use the controls in the top-right corner of the diagram to zoom and pan.*

```mermaid
flowchart LR
    UI["🖥️ Tauri v2 UI<br/>(Thumbnail & Quality Picker)"] --> Bridge{Platform Router}
    Bridge -->|Linux / Windows / macOS| Desktop["⚙️ Local Engine<br/>(Auto-configured yt-dlp)"]
    Bridge -->|Android| Mobile["📱 Kotlin YtDownPlugin<br/>(youtubedl-android)"]
    Desktop --> Progress["📊 Live Progress Stream"]
    Mobile --> Progress
    Progress --> File["💾 Local Media File"]
