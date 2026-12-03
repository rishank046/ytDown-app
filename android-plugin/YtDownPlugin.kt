package com.ytdown.downloader

import android.app.Activity
import android.media.MediaScannerConnection
import android.os.Environment
import android.webkit.WebView
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.yausername.ffmpeg.FFmpeg
import com.yausername.youtubedl_android.YoutubeDL
import com.yausername.youtubedl_android.YoutubeDLRequest
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

@InvokeArg
class FetchInfoArgs {
    lateinit var url: String
}

@InvokeArg
class DownloadArgs {
    lateinit var url: String
    var quality: String = "best"
    var ext: String = "mp4"
}

@TauriPlugin
class YtDownPlugin(private val activity: Activity) : Plugin(activity) {
    private val executor = Executors.newSingleThreadExecutor()
    private val initialized = AtomicBoolean(false)
    private val downloading = AtomicBoolean(false)

    companion object {
        private const val PROCESS_ID = "ytdown_active_job"
    }

    override fun load(webView: WebView) {
        super.load(webView)
        executor.execute { ensureInitialized() }
    }

    private fun ensureInitialized() {
        if (initialized.get()) return
        synchronized(this) {
            if (!initialized.get()) {
                val ctx = activity.applicationContext
                YoutubeDL.getInstance().init(ctx)
                FFmpeg.getInstance().init(ctx)
                initialized.set(true)
            }
        }
    }

    private fun formatDuration(seconds: Int): String {
        if (seconds <= 0) return ""
        val hrs = seconds / 3600
        val mins = (seconds % 3600) / 60
        val secs = seconds % 60
        return if (hrs > 0) {
            String.format("%d:%02d:%02d", hrs, mins, secs)
        } else {
            String.format("%d:%02d", mins, secs)
        }
    }

    private fun buildFormatSelector(height: Int?, ext: String): String {
        if (height == null) {
            return if (ext == "mp4") {
                "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio[ext=m4a]/bestvideo+bestaudio/best"
            } else {
                "bestvideo+bestaudio/best"
            }
        }
        return if (ext == "mp4") {
            "bestvideo[height=$height][ext=mp4]+bestaudio[ext=m4a]/" +
                "bestvideo[height=$height]+bestaudio[ext=m4a]/" +
                "bestvideo[height=$height]+bestaudio/" +
                "bestvideo[height<=$height][ext=mp4]+bestaudio[ext=m4a]/" +
                "bestvideo[height<=$height]+bestaudio[ext=m4a]/" +
                "bestvideo[height<=$height]+bestaudio/" +
                "best[height<=$height]/best"
        } else {
            "bestvideo[height=$height]+bestaudio/bestvideo[height<=$height]+bestaudio/best[height<=$height]/best"
        }
    }

    @Command
    fun updateEngine(invoke: Invoke) {
        executor.execute {
            try {
                ensureInitialized()
                val status = YoutubeDL.getInstance().updateYoutubeDL(
                    activity.applicationContext,
                    YoutubeDL.UpdateChannel.STABLE
                )
                val res = JSObject()
                res.put("message", "Engine update status: ${status?.name ?: "OK"}")
                invoke.resolve(res)
            } catch (e: Exception) {
                invoke.reject(e.message ?: "Failed to update yt-dlp")
            }
        }
    }

    @Command
    fun fetchInfo(invoke: Invoke) {
        val args = invoke.parseArgs(FetchInfoArgs::class.java)
        executor.execute {
            try {
                ensureInitialized()
                val info = YoutubeDL.getInstance().getInfo(args.url)
                val byHeight = sortedMapOf<Int, Int>(compareByDescending { it })

                info.formats?.forEach { fmt ->
                    val vcodec = fmt.vcodec ?: "none"
                    val h = fmt.height
                    if (vcodec != "none" && h >= 144) {
                        val fps = fmt.fps
                        val prev = byHeight[h] ?: 0
                        if (fps > prev) {
                            byHeight[h] = fps
                        }
                    }
                }

                val qualities = JSArray()
                for ((h, fps) in byHeight) {
                    var label = when (h) {
                        2160 -> "2160p (4K)"
                        1440 -> "1440p (2K)"
                        else -> "${h}p"
                    }
                    if (fps > 30) {
                        label = "$label · ${fps}fps"
                    }
                    qualities.put(JSObject().apply {
                        put("value", "${h}p")
                        put("label", label)
                    })
                }

                if (qualities.length() == 0) {
                    qualities.put(JSObject().apply {
                        put("value", "best")
                        put("label", "Best Available")
                    })
                }
                qualities.put(JSObject().apply {
                    put("value", "audio")
                    put("label", "Audio Only (MP3)")
                })

                val res = JSObject().apply {
                    put("title", info.title ?: "Untitled Video")
                    put("channel", info.uploader ?: "")
                    put("duration", formatDuration(info.duration))
                    put("thumbnail", info.thumbnail ?: "")
                    put("qualities", qualities)
                }
                invoke.resolve(res)
            } catch (e: Exception) {
                invoke.reject(e.message ?: "Failed to fetch video info")
            }
        }
    }

    @Command
    fun startDownload(invoke: Invoke) {
        val args = invoke.parseArgs(DownloadArgs::class.java)
        if (!downloading.compareAndSet(false, true)) {
            invoke.reject("Another download is already running.")
            return
        }

        executor.execute {
            try {
                ensureInitialized()
                val downloadsBase = Environment.getExternalStoragePublicDirectory(
                    Environment.DIRECTORY_DOWNLOADS
                )
                val outDir = File(downloadsBase, "ytDown")
                if (!outDir.exists()) outDir.mkdirs()

                val request = YoutubeDLRequest(args.url)
                request.addOption("--no-playlist")
                request.addOption("-N", "4")
                request.addOption("-o", File(outDir, "%(title).120B.%(ext)s").absolutePath)

                val q = args.quality.trim().lowercase()
                val container = if (args.ext == "mkv" || args.ext == "webm") args.ext else "mp4"

                when {
                    q == "audio" || q == "mp3" -> {
                        request.addOption("-f", "bestaudio/best")
                        request.addOption("-x")
                        request.addOption("--audio-format", "mp3")
                    }
                    q == "best" -> {
                        request.addOption("-f", buildFormatSelector(null, container))
                        request.addOption("--merge-output-format", container)
                    }
                    else -> {
                        val height = q.removeSuffix("p").toIntOrNull()
                        request.addOption("-f", buildFormatSelector(height, container))
                        request.addOption("--merge-output-format", container)
                    }
                }

                YoutubeDL.getInstance().execute(request, PROCESS_ID) { progress, etaInSeconds, line ->
                    val pct = progress.toDouble().coerceIn(0.0, 99.0)
                    val msg = if (line.contains("[Merger]") || line.contains("[ExtractAudio]")) {
                        "Merging audio & video..."
                    } else if (etaInSeconds > 0) {
                        "Downloading ${"%.1f".format(pct)}% (ETA ${etaInSeconds}s)"
                    } else {
                        "Downloading ${"%.1f".format(pct)}%"
                    }
                    trigger("download-progress", JSObject().apply {
                        put("progress", pct)
                        put("message", msg)
                    })
                }

                MediaScannerConnection.scanFile(
                    activity.applicationContext,
                    arrayOf(outDir.absolutePath),
                    null,
                    null
                )

                invoke.resolve(JSObject().apply {
                    put("path", outDir.absolutePath)
                })
            } catch (e: Exception) {
                invoke.reject(e.message ?: "Download failed")
            } finally {
                downloading.set(false)
            }
        }
    }

    @Command
    fun cancelDownload(invoke: Invoke) {
        YoutubeDL.getInstance().destroyProcessById(PROCESS_ID)
        invoke.resolve()
    }
}
