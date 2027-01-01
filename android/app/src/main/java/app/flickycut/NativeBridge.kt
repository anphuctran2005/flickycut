package app.flickycut

/**
 * Contract interface mirroring FlickyCut's `FC_ABI` v21 (`platform/fc_platform.h`)
 * for future JNI integration with `libflickycut_core.so` once the Android NDK is added.
 *
 * When the native shared library is not bundled, [NativeBridge.current] gracefully
 * falls back to [PureKotlinFallbackBridge] so the Android app remains runnable offline.
 */
interface FlickyCoreBridge {
    val isNativeLoaded: Boolean
    fun abiVersion(): Int
    fun coreVersion(): String
    fun ticksPerSec(): Long
    fun validateProjectJson(projectJson: String): Boolean
    fun countSrtCues(srtText: String): Int
    fun init(width: Int, height: Int): Int
    fun shutdown()
    fun setLanguage(vietnamese: Boolean)
    fun openMedia(path: String): Long
    fun closeMedia(handle: Long): Int
    fun seekMedia(handle: Long, timeTicks: Long): Int
    fun renderExport(projectJson: String, preset: ExportPreset, outputPath: String): Int
    fun lastError(): String
}

object NativeBridge {
    const val EXPECTED_FC_ABI = 21
    const val EXPECTED_TICKS_PER_SEC = 705_600_000L

    const val FC_OK = 0
    const val FC_FAIL = -1
    const val FC_BAD_HANDLE = -2
    const val FC_BUSY = -3
    const val FC_EOS = -4
    const val FC_NO_STREAM = -5
    const val FC_UNSUPPORTED = -6
    const val FC_LOST = -7

    val current: FlickyCoreBridge by lazy {
        if (tryLoadNativeLibrary()) JniCoreBridge() else PureKotlinFallbackBridge()
    }

    private fun tryLoadNativeLibrary(): Boolean = runCatching {
        System.loadLibrary("flickycut_core")
        true
    }.getOrDefault(false)

    // External JNI declarations matching `android/core/src/lib.rs` (`libflickycut_core.so`).
    @JvmStatic private external fun nativeAbiVersion(): Int
    @JvmStatic private external fun nativeCoreVersion(): String
    @JvmStatic private external fun nativeTicksPerSec(): Long
    @JvmStatic private external fun nativeValidateProjectJson(projectJson: String): Boolean
    @JvmStatic private external fun nativeCountSrtCues(srtText: String): Int
    @JvmStatic private external fun nativeInit(width: Int, height: Int): Int
    @JvmStatic private external fun nativeShutdown()
    @JvmStatic private external fun nativeSetLanguage(vietnamese: Boolean)
    @JvmStatic private external fun nativeOpenMedia(path: String): Long
    @JvmStatic private external fun nativeCloseMedia(handle: Long): Int
    @JvmStatic private external fun nativeSeekMedia(handle: Long, timeTicks: Long): Int
    @JvmStatic private external fun nativeRenderExport(
        projectJson: String,
        width: Int,
        height: Int,
        fps: Int,
        codec: String,
        bitrateMbps: Int,
        audioOnly: Boolean,
        audioFormat: String,
        outputPath: String
    ): Int
    @JvmStatic private external fun nativeLastError(): String

    private class JniCoreBridge : FlickyCoreBridge {
        override val isNativeLoaded: Boolean = true
        override fun abiVersion(): Int = nativeAbiVersion()
        override fun coreVersion(): String = nativeCoreVersion()
        override fun ticksPerSec(): Long = nativeTicksPerSec()
        override fun validateProjectJson(projectJson: String): Boolean = nativeValidateProjectJson(projectJson)
        override fun countSrtCues(srtText: String): Int = nativeCountSrtCues(srtText)
        override fun init(width: Int, height: Int): Int = nativeInit(width, height)
        override fun shutdown() = nativeShutdown()
        override fun setLanguage(vietnamese: Boolean) = nativeSetLanguage(vietnamese)
        override fun openMedia(path: String): Long = nativeOpenMedia(path)
        override fun closeMedia(handle: Long): Int = nativeCloseMedia(handle)
        override fun seekMedia(handle: Long, timeTicks: Long): Int = nativeSeekMedia(handle, timeTicks)
        override fun renderExport(projectJson: String, preset: ExportPreset, outputPath: String): Int {
            val (w, h) = Aspect.WIDE.size(preset.resolution)
            return nativeRenderExport(
                projectJson,
                w,
                h,
                preset.fps,
                preset.codec.id,
                preset.bitrateMbps,
                preset.audioOnly,
                preset.audioFormat.id,
                outputPath
            )
        }
        override fun lastError(): String = nativeLastError()
    }

    private class PureKotlinFallbackBridge : FlickyCoreBridge {
        override val isNativeLoaded: Boolean = false
        private var lastMsg: String = ""

        override fun abiVersion(): Int = EXPECTED_FC_ABI
        override fun coreVersion(): String = "0.1.0-kotlin"
        override fun ticksPerSec(): Long = EXPECTED_TICKS_PER_SEC
        override fun validateProjectJson(projectJson: String): Boolean {
            val trimmed = projectJson.trim()
            return trimmed.startsWith("{") && trimmed.endsWith("}")
        }
        override fun countSrtCues(srtText: String): Int =
            srtText.lineSequence().count { it.contains("-->") }
        override fun init(width: Int, height: Int): Int = FC_OK
        override fun shutdown() {}
        override fun setLanguage(vietnamese: Boolean) {
            Strings.setLanguage(vietnamese)
        }
        override fun openMedia(path: String): Long = 1L
        override fun closeMedia(handle: Long): Int = FC_OK
        override fun seekMedia(handle: Long, timeTicks: Long): Int = FC_OK
        override fun renderExport(projectJson: String, preset: ExportPreset, outputPath: String): Int {
            lastMsg = Strings.tr(
                "Đang chạy chế độ Kotlin thuần (chưa gắn NDK libflickycut_core.so).",
                "Running pure-Kotlin fallback (NDK libflickycut_core.so not bundled yet)."
            )
            return FC_UNSUPPORTED
        }
        override fun lastError(): String = lastMsg
    }
}
