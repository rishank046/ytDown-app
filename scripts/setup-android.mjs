import fs from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const androidAppDir = path.join(root, "src-tauri", "gen", "android", "app");

if (!fs.existsSync(androidAppDir)) {
  console.error("Error: Run 'npx tauri android init' first.");
  process.exit(1);
}

// 1. Copy YtDownPlugin.kt
const pluginSrc = path.join(root, "android-plugin", "YtDownPlugin.kt");
const pluginDestDir = path.join(
  androidAppDir,
  "src",
  "main",
  "java",
  "com",
  "ytdown",
  "downloader"
);
fs.mkdirSync(pluginDestDir, { recursive: true });
fs.copyFileSync(pluginSrc, path.join(pluginDestDir, "YtDownPlugin.kt"));
console.log("Copied YtDownPlugin.kt");

// 2. Patch build.gradle.kts
const gradlePath = path.join(androidAppDir, "build.gradle.kts");
let gradle = fs.readFileSync(gradlePath, "utf8");

if (!gradle.includes("youtubedl-android")) {
  gradle = gradle.replace(
    /dependencies\s*\{/,
    `dependencies {\n    implementation("io.github.junkfood02.youtubedl-android:library:0.18.1")\n    implementation("io.github.junkfood02.youtubedl-android:ffmpeg:0.18.1")`
  );
}

if (!gradle.includes("useLegacyPackaging")) {
  gradle = gradle.replace(
    /android\s*\{/,
    `android {\n    packaging {\n        jniLibs {\n            useLegacyPackaging = true\n        }\n    }`
  );
}

if (!gradle.includes("signingConfigs.getByName(\"debug\")")) {
  gradle = gradle.replace(
    /buildTypes\s*\{\s*getByName\("release"\)\s*\{/,
    `buildTypes {\n        getByName("release") {\n            signingConfig = signingConfigs.getByName("debug")`
  );
}

fs.writeFileSync(gradlePath, gradle, "utf8");
console.log("Updated build.gradle.kts with youtubedl-android");

// 3. Patch AndroidManifest.xml
const manifestPath = path.join(androidAppDir, "src", "main", "AndroidManifest.xml");
let manifest = fs.readFileSync(manifestPath, "utf8");

if (!manifest.includes("WRITE_EXTERNAL_STORAGE")) {
  manifest = manifest.replace(
    /<application/,
    `    <uses-permission android:name="android.permission.INTERNET" />\n    <uses-permission android:name="android.permission.WRITE_EXTERNAL_STORAGE" android:maxSdkVersion="28" />\n\n    <application`
  );
}
if (!manifest.includes("requestLegacyExternalStorage")) {
  manifest = manifest.replace(
    /<application/,
    `<application android:requestLegacyExternalStorage="true"`
  );
}

fs.writeFileSync(manifestPath, manifest, "utf8");
console.log("Updated AndroidManifest.xml");
