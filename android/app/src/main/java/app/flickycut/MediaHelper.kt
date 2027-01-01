package app.flickycut

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import android.provider.OpenableColumns
import kotlin.math.max
import kotlin.math.roundToInt

/**
 * Real metadata extracted from a local media `Uri` via Android built-in APIs.
 */
data class MediaMeta(
    val durationMs: Long,
    val width: Int,
    val height: Int,
    val isVideo: Boolean,
    val displayName: String,
    val hasAudio: Boolean = true,
    val isStill: Boolean = false
)

/**
 * Zero-dependency local media metadata probing and scaled frame extraction helper
 * backed by Android's built-in [MediaMetadataRetriever] and [BitmapFactory].
 */
object MediaHelper {

    private val IMAGE_EXTENSIONS = setOf("jpg", "jpeg", "png", "webp", "bmp", "gif", "heic", "heif")
    private val VIDEO_EXTENSIONS = setOf("mp4", "mov", "mkv", "webm", "avi", "m4v", "3gp", "ts")
    private val AUDIO_EXTENSIONS = setOf("mp3", "m4a", "aac", "wav", "ogg", "opus", "flac")

    /**
     * Resolves a human-readable display name for a content/file [Uri].
     */
    fun displayName(ctx: Context, uri: Uri): String {
        runCatching {
            ctx.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst()) {
                    val idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) {
                        val name = c.getString(idx)
                        if (!name.isNullOrBlank()) return name
                    }
                }
            }
        }
        return uri.lastPathSegment?.substringAfterLast('/')?.takeIf { it.isNotBlank() } ?: "media"
    }

    /**
     * Probes real duration, dimensions, and media type for [uri] safely.
     * Returns `null` if the URI cannot be inspected.
     */
    fun probe(ctx: Context, uri: Uri): MediaMeta? = runCatching {
        val name = displayName(ctx, uri)
        val mime = runCatching { ctx.contentResolver.getType(uri) }.getOrNull()
        val ext = name.substringAfterLast('.', "").lowercase()

        if (isImage(mime, ext)) {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            ctx.contentResolver.openInputStream(uri)?.use { stream ->
                BitmapFactory.decodeStream(stream, null, bounds)
            }
            val w = bounds.outWidth.coerceAtLeast(0)
            val h = bounds.outHeight.coerceAtLeast(0)
            return@runCatching MediaMeta(
                durationMs = 5_000L,
                width = w,
                height = h,
                isVideo = false,
                displayName = name,
                hasAudio = false,
                isStill = true
            )
        }

        val retriever = MediaMetadataRetriever()
        try {
            retriever.setDataSource(ctx, uri)
            val durMs = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)
                ?.toLongOrNull()
                ?.coerceAtLeast(0L)
                ?: 0L
            val rawW = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH)
                ?.toIntOrNull()
                ?.coerceAtLeast(0)
                ?: 0
            val rawH = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT)
                ?.toIntOrNull()
                ?.coerceAtLeast(0)
                ?: 0
            val rotation = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION)
                ?.toIntOrNull()
                ?: 0
            val hasVideoFlag = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_HAS_VIDEO)
                ?.equals("yes", ignoreCase = true) == true
            val hasAudioFlag = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_HAS_AUDIO)
                ?.equals("yes", ignoreCase = true) == true

            val swapped = rotation == 90 || rotation == 270
            val w = if (swapped) rawH else rawW
            val h = if (swapped) rawW else rawH
            val isVideo = hasVideoFlag || (w > 0 && h > 0) || isVideo(mime, ext)
            val hasAudio = hasAudioFlag || isAudio(mime, ext)

            MediaMeta(
                durationMs = durMs,
                width = w,
                height = h,
                isVideo = isVideo,
                displayName = name,
                hasAudio = hasAudio,
                isStill = false
            )
        } finally {
            runCatching { retriever.release() }
        }
    }.getOrNull()

    /**
     * Extracts a scaled preview [Bitmap] for a local video frame (at [timeMs]) or still image,
     * keeping the longest side capped at [maxSide] to prevent OOM on 4K/high-MP media.
     */
    fun extractFrame(ctx: Context, uri: Uri, timeMs: Long = 0L, maxSide: Int = 720): Bitmap? = runCatching {
        val safeMax = maxSide.coerceAtLeast(64)
        val mime = runCatching { ctx.contentResolver.getType(uri) }.getOrNull()
        val ext = displayName(ctx, uri).substringAfterLast('.', "").lowercase()

        if (isImage(mime, ext)) {
            return@runCatching decodeScaledImage(ctx, uri, safeMax)
        }

        val retriever = MediaMetadataRetriever()
        try {
            retriever.setDataSource(ctx, uri)
            val timeUs = timeMs.coerceAtLeast(0L) * 1_000L
            val rawW = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH)
                ?.toIntOrNull()
                ?.coerceAtLeast(0)
                ?: 0
            val rawH = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT)
                ?.toIntOrNull()
                ?.coerceAtLeast(0)
                ?: 0

            val frame = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1 && rawW > 0 && rawH > 0) {
                val (dstW, dstH) = fitDimensions(rawW, rawH, safeMax)
                retriever.getScaledFrameAtTime(
                    timeUs,
                    MediaMetadataRetriever.OPTION_CLOSEST_SYNC,
                    dstW,
                    dstH
                ) ?: retriever.getFrameAtTime(timeUs, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
            } else {
                retriever.getFrameAtTime(timeUs, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
            } ?: return@runCatching null

            scaleDownIfNeeded(frame, safeMax)
        } finally {
            runCatching { retriever.release() }
        }
    }.getOrNull()

    private fun decodeScaledImage(ctx: Context, uri: Uri, maxSide: Int): Bitmap? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        ctx.contentResolver.openInputStream(uri)?.use { stream ->
            BitmapFactory.decodeStream(stream, null, bounds)
        }
        val srcW = bounds.outWidth
        val srcH = bounds.outHeight
        if (srcW <= 0 || srcH <= 0) return null

        val sampleSize = calculateInSampleSize(srcW, srcH, maxSide)
        val opts = BitmapFactory.Options().apply {
            inSampleSize = sampleSize
            inPreferredConfig = Bitmap.Config.ARGB_8888
        }
        val decoded = ctx.contentResolver.openInputStream(uri)?.use { stream ->
            BitmapFactory.decodeStream(stream, null, opts)
        } ?: return null

        return scaleDownIfNeeded(decoded, maxSide)
    }

    private fun calculateInSampleSize(width: Int, height: Int, maxSide: Int): Int {
        var sample = 1
        var longest = max(width, height)
        while (longest / 2 >= maxSide) {
            sample *= 2
            longest /= 2
        }
        return sample.coerceAtLeast(1)
    }

    private fun fitDimensions(width: Int, height: Int, maxSide: Int): Pair<Int, Int> {
        val longest = max(width, height)
        if (longest <= maxSide) return width.coerceAtLeast(1) to height.coerceAtLeast(1)
        val scale = maxSide.toFloat() / longest.toFloat()
        return (width * scale).roundToInt().coerceAtLeast(1) to
            (height * scale).roundToInt().coerceAtLeast(1)
    }

    private fun scaleDownIfNeeded(src: Bitmap, maxSide: Int): Bitmap {
        val longest = max(src.width, src.height)
        if (longest <= maxSide) return src
        val (dstW, dstH) = fitDimensions(src.width, src.height, maxSide)
        val scaled = Bitmap.createScaledBitmap(src, dstW, dstH, true)
        if (scaled !== src) {
            src.recycle()
        }
        return scaled
    }

    private fun isImage(mime: String?, ext: String): Boolean =
        mime?.startsWith("image/", ignoreCase = true) == true || ext in IMAGE_EXTENSIONS

    private fun isVideo(mime: String?, ext: String): Boolean =
        mime?.startsWith("video/", ignoreCase = true) == true || ext in VIDEO_EXTENSIONS

    private fun isAudio(mime: String?, ext: String): Boolean =
        mime?.startsWith("audio/", ignoreCase = true) == true || ext in AUDIO_EXTENSIONS
}
