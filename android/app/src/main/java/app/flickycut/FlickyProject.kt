package app.flickycut

import org.json.JSONArray
import org.json.JSONObject
import java.util.Locale
import kotlin.math.roundToLong

/**
 * Lightweight Kotlin data model matching FlickyCut `.flicky` v17/v18 projects.
 * Times are stored in 100 ns ticks (Media Foundation / FC_ABI unit): 1 second = 10_000_000 ticks.
 */
object FlickyTime {
    const val TICKS_PER_SEC: Long = 10_000_000L

    fun secToTicks(seconds: Double): Long = (seconds * TICKS_PER_SEC).roundToLong()
    fun ticksToSec(ticks: Long): Double = ticks.toDouble() / TICKS_PER_SEC.toDouble()

    fun formatTimecode(ticks: Long): String {
        val totalMs = (ticks.coerceAtLeast(0L) / 10_000L)
        val hours = totalMs / 3_600_000L
        val minutes = (totalMs % 3_600_000L) / 60_000L
        val seconds = (totalMs % 60_000L) / 1_000L
        val tenths = (totalMs % 1_000L) / 100L
        return if (hours > 0L) {
            String.format(Locale.US, "%d:%02d:%02d.%d", hours, minutes, seconds, tenths)
        } else {
            String.format(Locale.US, "%02d:%02d.%d", minutes, seconds, tenths)
        }
    }
}

enum class Aspect(val id: String, val ratioW: Float, val ratioH: Float, val labelEn: String, val labelVi: String) {
    WIDE("16:9", 16f, 9f, "YouTube / Wide", "YouTube / Ngang"),
    TALL("9:16", 9f, 16f, "Reels / TikTok", "Reels / Dọc"),
    SQUARE("1:1", 1f, 1f, "Square Feed", "Vuông"),
    PORTRAIT("4:5", 4f, 5f, "Portrait Post", "Chân dung");

    fun label(): String = Strings.tr(labelVi, labelEn)

    fun next(): Aspect = values()[(ordinal + 1) % values().size]

    fun size(resolution: ExportResolution): Pair<Int, Int> {
        val longEdge = resolution.longEdge
        val shortEdge = resolution.shortEdge
        return when (this) {
            WIDE -> longEdge to shortEdge
            TALL -> shortEdge to longEdge
            SQUARE -> shortEdge to shortEdge
            PORTRAIT -> shortEdge to ((shortEdge * 5) / 4)
        }
    }

    companion object {
        fun fromId(id: String?): Aspect = values().firstOrNull { it.id == id } ?: WIDE
    }
}

enum class ExportResolution(val id: String, val shortEdge: Int, val longEdge: Int, val defaultMbps: Int) {
    HD_720("720p", 720, 1280, 6),
    FHD_1080("1080p", 1080, 1920, 12),
    UHD_4K("4K", 2160, 3840, 35)
}

enum class ExportCodec(val id: String, val efficiency: Float) {
    H264("H.264", 1.0f),
    HEVC("HEVC", 0.65f)
}

enum class AudioFormat(val id: String, val kbps: Int) {
    M4A("M4A", 192),
    WAV("WAV", 1536),
    MP3("MP3", 256)
}

data class ExportPreset(
    var resolution: ExportResolution = ExportResolution.FHD_1080,
    var fps: Int = 30,
    var codec: ExportCodec = ExportCodec.H264,
    var bitrateMbps: Int = 12,
    var audioOnly: Boolean = false,
    var audioFormat: AudioFormat = AudioFormat.M4A
) {
    companion object {
        val FPS_OPTIONS = listOf(24, 25, 30, 50, 60)
    }

    fun estimateSizeBytes(durationTicks: Long): Long {
        val sec = FlickyTime.ticksToSec(durationTicks).coerceAtLeast(1.0)
        return if (audioOnly) {
            ((audioFormat.kbps * 1000.0 / 8.0) * sec).toLong()
        } else {
            val videoBps = bitrateMbps * 1_000_000.0 * codec.efficiency
            val audioBps = 192_000.0
            (((videoBps + audioBps) / 8.0) * sec).toLong()
        }
    }

    fun estimateSizeLabel(durationTicks: Long): String {
        val mb = estimateSizeBytes(durationTicks) / (1024.0 * 1024.0)
        return if (mb >= 1024.0) {
            String.format(Locale.US, "%.2f GB", mb / 1024.0)
        } else {
            String.format(Locale.US, "%.1f MB", mb)
        }
    }

    fun toJson(): JSONObject = JSONObject().apply {
        put("resolution", resolution.id)
        put("fps", fps)
        put("codec", codec.id)
        put("bitrate_mbps", bitrateMbps)
        put("audio_only", audioOnly)
        put("audio_format", audioFormat.id)
    }
}

data class MediaItem(
    val id: Int,
    val path: String,
    val name: String,
    val durationTicks: Long,
    val width: Int = 0,
    val height: Int = 0,
    val hasAudio: Boolean = true,
    val isStill: Boolean = false
) {
    fun toJson(): JSONObject = JSONObject().apply {
        put("id", id)
        put("path", path)
        put("name", name)
        put("duration", durationTicks)
        put("w", width)
        put("h", height)
        put("audio", hasAudio)
        put("still", isStill)
    }

    companion object {
        fun fromJson(obj: JSONObject): MediaItem = MediaItem(
            id = obj.optInt("id", 0),
            path = obj.optString("path", ""),
            name = obj.optString("name", obj.optString("path", "clip").substringAfterLast('/').substringAfterLast('\\')),
            durationTicks = obj.optLong("duration", FlickyTime.secToTicks(5.0)),
            width = obj.optInt("w", 0),
            height = obj.optInt("h", 0),
            hasAudio = obj.optBoolean("audio", true),
            isStill = obj.optBoolean("still", false)
        )
    }
}

data class Clip(
    val id: Int,
    val mediaId: Int,
    val label: String,
    var startTicks: Long,
    var lengthTicks: Long,
    var inTicks: Long = 0L,
    var speed: Float = 1.0f,
    var volume: Float = 1.0f
) {
    val endTicks: Long get() = startTicks + lengthTicks

    fun toJson(): JSONObject = JSONObject().apply {
        put("id", id)
        put("media", mediaId)
        put("label", label)
        put("start", startTicks)
        put("len", lengthTicks)
        put("in", inTicks)
        put("speed", speed.toDouble())
        put("volume", volume.toDouble())
    }

    companion object {
        fun fromJson(obj: JSONObject): Clip = Clip(
            id = obj.optInt("id", 0),
            mediaId = obj.optInt("media", 0),
            label = obj.optString("label", "Clip"),
            startTicks = obj.optLong("start", 0L),
            lengthTicks = obj.optLong("len", FlickyTime.secToTicks(4.0)),
            inTicks = obj.optLong("in", 0L),
            speed = obj.optDouble("speed", 1.0).toFloat(),
            volume = obj.optDouble("volume", 1.0).toFloat()
        )
    }
}

data class Layer(
    val id: Int,
    val lane: Int, // 0..3 overlay lanes
    val label: String,
    var startTicks: Long,
    var lengthTicks: Long,
    var opacity: Float = 1.0f
) {
    val endTicks: Long get() = startTicks + lengthTicks

    fun toJson(): JSONObject = JSONObject().apply {
        put("id", id)
        put("lane", lane)
        put("label", label)
        put("start", startTicks)
        put("len", lengthTicks)
        put("opacity", opacity.toDouble())
    }

    companion object {
        fun fromJson(obj: JSONObject): Layer = Layer(
            id = obj.optInt("id", 0),
            lane = obj.optInt("lane", 0).coerceIn(0, 3),
            label = obj.optString("label", "Overlay"),
            startTicks = obj.optLong("start", 0L),
            lengthTicks = obj.optLong("len", FlickyTime.secToTicks(3.0)),
            opacity = obj.optDouble("opacity", 1.0).toFloat()
        )
    }
}

data class Title(
    val id: Int,
    val lane: Int, // 0..2 title lanes
    var text: String,
    var startTicks: Long,
    var lengthTicks: Long,
    var font: String = "Sans",
    var bold: Boolean = true
) {
    val endTicks: Long get() = startTicks + lengthTicks

    fun toJson(): JSONObject = JSONObject().apply {
        put("id", id)
        put("lane", lane)
        put("text", text)
        put("start", startTicks)
        put("len", lengthTicks)
        put("font", font)
        put("bold", bold)
    }

    companion object {
        fun fromJson(obj: JSONObject): Title = Title(
            id = obj.optInt("id", 0),
            lane = obj.optInt("lane", 0).coerceIn(0, 2),
            text = obj.optString("text", "Title"),
            startTicks = obj.optLong("start", 0L),
            lengthTicks = obj.optLong("len", FlickyTime.secToTicks(3.0)),
            font = obj.optString("font", "Sans"),
            bold = obj.optBoolean("bold", true)
        )
    }
}

data class Sound(
    val id: Int,
    val lane: Int, // 0..3 audio lanes
    val label: String,
    var startTicks: Long,
    var lengthTicks: Long,
    var volume: Float = 1.0f
) {
    val endTicks: Long get() = startTicks + lengthTicks

    fun toJson(): JSONObject = JSONObject().apply {
        put("id", id)
        put("lane", lane)
        put("label", label)
        put("start", startTicks)
        put("len", lengthTicks)
        put("volume", volume.toDouble())
    }

    companion object {
        fun fromJson(obj: JSONObject): Sound = Sound(
            id = obj.optInt("id", 0),
            lane = obj.optInt("lane", 0).coerceIn(0, 3),
            label = obj.optString("label", "Audio"),
            startTicks = obj.optLong("start", 0L),
            lengthTicks = obj.optLong("len", FlickyTime.secToTicks(6.0)),
            volume = obj.optDouble("volume", 1.0).toFloat()
        )
    }
}

data class FlickyProject(
    var version: Int = SCHEMA_VERSION,
    var name: String = "Untitled",
    var aspect: Aspect = Aspect.WIDE,
    var uri: String? = null,
    val media: MutableList<MediaItem> = mutableListOf(),
    val clips: MutableList<Clip> = mutableListOf(),
    val layers: MutableList<Layer> = mutableListOf(),
    val titles: MutableList<Title> = mutableListOf(),
    val sounds: MutableList<Sound> = mutableListOf(),
    var exportPreset: ExportPreset = ExportPreset(),
    var updatedAtMs: Long = System.currentTimeMillis()
) {
    companion object {
        const val SCHEMA_VERSION = 18

        fun createStarter(aspect: Aspect, name: String): FlickyProject {
            val s = FlickyTime::secToTicks
            val project = FlickyProject(
                name = name,
                aspect = aspect
            )
            project.media.add(MediaItem(1, "", "intro_scene.mp4", s(6.5), 1920, 1080))
            project.media.add(MediaItem(2, "", "broll_city.mp4", s(5.0), 1920, 1080))
            project.media.add(MediaItem(3, "", "music_bed.m4a", s(11.5), 0, 0, hasAudio = true))

            project.clips.add(Clip(101, 1, "Intro Scene", s(0.0), s(6.5)))
            project.clips.add(Clip(102, 2, "City B-Roll", s(6.5), s(5.0)))
            project.layers.add(Layer(201, 0, "Logo Bug", s(0.5), s(4.0)))
            project.layers.add(Layer(202, 1, "Lower Third", s(5.5), s(4.5)))
            project.titles.add(Title(301, 0, "FLICKYCUT STUDIO", s(0.8), s(3.2)))
            project.titles.add(Title(302, 1, "Smooth timeline on Android", s(6.8), s(3.8)))
            project.sounds.add(Sound(401, 0, "Background Beat", s(0.0), s(11.5), 0.78f))
            project.sounds.add(Sound(402, 1, "Whoosh Transition", s(6.2), s(1.1), 0.9f))
            return project
        }

        fun fromJson(raw: String, uri: String? = null): FlickyProject {
            val obj = JSONObject(raw)
            val proj = FlickyProject(
                version = obj.optInt("version", SCHEMA_VERSION),
                name = obj.optString("name", "Imported Project"),
                aspect = Aspect.fromId(obj.optString("aspect", obj.optString("frame", "16:9"))),
                uri = uri,
                updatedAtMs = obj.optLong("updated_at", System.currentTimeMillis())
            )
            obj.optJSONArray("media")?.let { arr ->
                for (i in 0 until arr.length()) {
                    arr.optJSONObject(i)?.let { proj.media.add(MediaItem.fromJson(it)) }
                }
            }
            obj.optJSONArray("clips")?.let { arr ->
                for (i in 0 until arr.length()) {
                    arr.optJSONObject(i)?.let { proj.clips.add(Clip.fromJson(it)) }
                }
            }
            obj.optJSONArray("layers")?.let { arr ->
                for (i in 0 until arr.length()) {
                    arr.optJSONObject(i)?.let { proj.layers.add(Layer.fromJson(it)) }
                }
            }
            obj.optJSONArray("titles")?.let { arr ->
                for (i in 0 until arr.length()) {
                    arr.optJSONObject(i)?.let { proj.titles.add(Title.fromJson(it)) }
                }
            }
            obj.optJSONArray("sounds")?.let { arr ->
                for (i in 0 until arr.length()) {
                    arr.optJSONObject(i)?.let { proj.sounds.add(Sound.fromJson(it)) }
                }
            }
            return proj
        }
    }

    fun durationTicks(): Long {
        val maxClip = clips.maxOfOrNull { it.endTicks } ?: 0L
        val maxLayer = layers.maxOfOrNull { it.endTicks } ?: 0L
        val maxTitle = titles.maxOfOrNull { it.endTicks } ?: 0L
        val maxSound = sounds.maxOfOrNull { it.endTicks } ?: 0L
        return maxOf(maxClip, maxLayer, maxTitle, maxSound, FlickyTime.secToTicks(10.0))
    }

    fun toJsonString(): String = JSONObject().apply {
        put("version", version)
        put("name", name)
        put("aspect", aspect.id)
        put("updated_at", updatedAtMs)
        put("media", JSONArray().apply { media.forEach { put(it.toJson()) } })
        put("clips", JSONArray().apply { clips.forEach { put(it.toJson()) } })
        put("layers", JSONArray().apply { layers.forEach { put(it.toJson()) } })
        put("titles", JSONArray().apply { titles.forEach { put(it.toJson()) } })
        put("sounds", JSONArray().apply { sounds.forEach { put(it.toJson()) } })
        put("export", exportPreset.toJson())
    }.toString(2)
}
