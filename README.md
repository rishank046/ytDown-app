# ytDown App (Tauri v2)

Single-project desktop & mobile YouTube downloader with thumbnail preview, per-video quality picker, live progress, and automatic local engine setup.

- **Linux:** AppImage (`npm run build:linux`)
- **Windows:** NSIS `.exe` (`npm run build:windows`)
- **macOS:** `.dmg` (`npm run build:macos`)
- **Android:** `.apk` via Kotlin `YtDownPlugin` + `youtubedl-android` (`npm run android:init && npm run android:build`)

## Build Linux AppImage Locally

```bash
npm install
npm run build:linux
```

The AppImage will be generated in `src-tauri/target/release/bundle/appimage/`.

## Build All 4 Platforms Automatically

Push to GitHub with a tag like `v1.0.0` (or trigger **Build All Platforms** manually in Actions) to build Linux AppImage, Windows `.exe`, macOS `.dmg`, and Android `.apk` via `.github/workflows/build.yml`.
