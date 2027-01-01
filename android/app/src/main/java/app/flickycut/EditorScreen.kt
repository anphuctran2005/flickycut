package app.flickycut

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.util.LruCache
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.animation.DecelerateInterpolator
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.TextView
import android.widget.Toast
import java.util.concurrent.Executors

/**
 * FlickyCut Editor Shell:
 * - Top bar (Back, project name, aspect badge, VI/EN, Export)
 * - Preview stage showing selected aspect ratio + safe area frame + playhead timecode
 * - Transport bar (Play/Pause, Undo/Redo, Aspect switcher, Snap indicator)
 * - Custom Canvas TimelineView (scroll, pinch-to-zoom, scrub, snap guide, multi-lane)
 * - Bottom tool strip (Trim, Speed, Color, FX, Text, Sticker, Audio, Export)
 * - Dark studio tool panel sheet
 */
class EditorScreen(
    context: Context,
    private val project: FlickyProject,
    private val onBackHome: () -> Unit,
    private val onToggleLanguage: () -> Unit,
    private val onExportClick: () -> Unit
) : LinearLayout(context) {

    private data class TextPreset(
        val id: String,
        val vi: String,
        val en: String,
        val swatchColor: Int,
        val textColor: Int,
        val bgColor: Int? = null,
        val bold: Boolean = true,
        val italic: Boolean = false,
        val serif: Boolean = false,
        val glowColor: Int? = null
    ) {
        fun label(): String = Strings.tr(vi, en)
    }

    private val textPresets = listOf(
        TextPreset("bold_reel", "Chữ đậm Reel", "Bold Reel", 0xFFFFFFFF.toInt(), 0xFFFFFFFF.toInt(), bold = true),
        TextPreset("neon_glow", "Phát sáng Neon", "Neon Glow", 0xFF3DF5FF.toInt(), 0xFFE8FDFF.toInt(), bold = true, glowColor = 0xFF00E5FF.toInt()),
        TextPreset("clean_sub", "Phụ đề sạch", "Clean Sub", 0xFF9AA3AD.toInt(), 0xFFFFFFFF.toInt(), bgColor = 0xB8090B0E.toInt(), bold = false),
        TextPreset("cinema_serif", "Điện ảnh", "Cinema Serif", 0xFFE8DEC4.toInt(), 0xFFF5EFE0.toInt(), bold = false, italic = true, serif = true),
        TextPreset("karaoke_pop", "Karaoke nổi", "Karaoke Pop", FlickyTheme.TRACK_TITLE, FlickyTheme.TRACK_TITLE, bold = true),
        TextPreset("breaking_news", "Tin nóng", "Breaking News", FlickyTheme.WARN, FlickyTheme.TEXT, bgColor = 0xF2FF3B5C.toInt(), bold = true)
    )

    private var playheadTicks: Long = 0L
    private var playing: Boolean = false
    private var activeTool: String? = null
    private var selectedTextPreset: TextPreset? = null
    private var loudnessNormalized: Boolean = false
    private var autoDuckEnabled: Boolean = false
    private val smartMarkers: MutableList<Long> = mutableListOf()
    private var sheetAnimSeq: Int = 0
    private val sheetInterpolator = DecelerateInterpolator()

    private val handler = Handler(Looper.getMainLooper())
    private var lastFrameNs: Long = 0L
    private val frameExecutor = Executors.newSingleThreadExecutor()
    private val frameCache = object : LruCache<String, Bitmap>(12) {}
    private var currentPreviewBitmap: Bitmap? = null
    private var currentPreviewKey: String? = null
    private var activeFrameRequestId: Int = 0

    private lateinit var previewView: PreviewStageView
    private lateinit var timecodeLabel: TextView
    private lateinit var aspectBtn: TextView
    private lateinit var playBtn: TextView
    private lateinit var snapBadge: TextView
    private lateinit var timelineView: TimelineView
    private lateinit var toolSheetContainer: LinearLayout

    private val tickRunnable = object : Runnable {
        override fun run() {
            if (!playing) return
            val now = System.nanoTime()
            val dtSec = if (lastFrameNs == 0L) 0.016 else ((now - lastFrameNs) / 1_000_000_000.0).coerceIn(0.0, 0.1)
            lastFrameNs = now
            val next = playheadTicks + FlickyTime.secToTicks(dtSec)
            if (next >= project.durationTicks()) {
                playheadTicks = 0L
                setPlaying(false)
            } else {
                playheadTicks = next
            }
            updateTimecode()
            timelineView.setPlayheadTicks(playheadTicks, autoFollow = true)
            requestPreviewFrame()
            previewView.invalidate()
            handler.postDelayed(this, 16L)
        }
    }

    init {
        orientation = VERTICAL
        setBackgroundColor(FlickyTheme.BACK)

        // Top Bar
        val topBar = LinearLayout(context).apply {
            orientation = HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(FlickyTheme.PANEL)
            setPadding(dp(10), dp(10), dp(10), dp(10))
        }
        val backBtn = TextView(context).apply {
            text = "‹"
            setTextColor(FlickyTheme.TEXT)
            textSize = 24f
            gravity = Gravity.CENTER
            background = FlickyTheme.ripple(context, FlickyTheme.CARD, FlickyTheme.RADIUS_SM)
            setPadding(dp(12), dp(2), dp(12), dp(4))
            setOnClickListener {
                setPlaying(false)
                onBackHome()
            }
            FlickyTheme.attachPressScale(this, 0.92f)
        }
        val projTitle = TextView(context).apply {
            text = project.name
            setTextColor(FlickyTheme.TEXT)
            textSize = 15f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            setPadding(dp(10), 0, dp(8), 0)
            layoutParams = LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            isSingleLine = true
        }
        val langBtn = TextView(context).apply {
            text = Strings.langBadge
            setTextColor(FlickyTheme.DIM)
            textSize = 11.5f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            background = FlickyTheme.ripple(context, FlickyTheme.CARD, FlickyTheme.RADIUS_PILL, FlickyTheme.BORDER, 1f)
            setPadding(dp(10), dp(6), dp(10), dp(6))
            layoutParams = LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                marginEnd = dp(6)
            }
            setOnClickListener { onToggleLanguage() }
            FlickyTheme.attachPressScale(this, 0.94f)
        }
        val exportTopBtn = TextView(context).apply {
            text = Strings.tr("Xuất", "Export")
            setTextColor(FlickyTheme.BACK)
            textSize = 12.5f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            background = FlickyTheme.ripple(context, FlickyTheme.ACCENT, FlickyTheme.RADIUS_SM)
            setPadding(dp(12), dp(7), dp(12), dp(7))
            setOnClickListener { onExportClick() }
            FlickyTheme.attachPressScale(this, 0.94f)
        }

        topBar.addView(backBtn)
        topBar.addView(projTitle)
        topBar.addView(langBtn)
        topBar.addView(exportTopBtn)
        addView(topBar, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        addDivider()

        // Preview Stage
        previewView = PreviewStageView(context)
        addView(previewView, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))

        addDivider()

        // Transport Bar
        val transport = LinearLayout(context).apply {
            orientation = HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(FlickyTheme.PANEL)
            setPadding(dp(10), dp(8), dp(10), dp(8))
        }

        playBtn = TextView(context).apply {
            text = "▶"
            setTextColor(FlickyTheme.BACK)
            textSize = 14f
            gravity = Gravity.CENTER
            background = FlickyTheme.ripple(context, FlickyTheme.ACCENT, FlickyTheme.RADIUS_PILL)
            layoutParams = LayoutParams(dp(40), dp(34)).apply { marginEnd = dp(10) }
            setOnClickListener { setPlaying(!playing) }
            FlickyTheme.attachPressScale(this, 0.92f)
        }

        timecodeLabel = TextView(context).apply {
            setTextColor(FlickyTheme.TEXT)
            textSize = 12.5f
            typeface = Typeface.MONOSPACE
            layoutParams = LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }

        snapBadge = TextView(context).apply {
            text = Strings.tr("KHỚP", "SNAP")
            setTextColor(FlickyTheme.ACCENT_HI)
            textSize = 10f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            background = FlickyTheme.rounded(context, FlickyTheme.withAlpha(FlickyTheme.ACCENT, 0.2f), 4f)
            setPadding(dp(6), dp(3), dp(6), dp(3))
            visibility = INVISIBLE
            layoutParams = LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                marginEnd = dp(8)
            }
        }

        val undoBtn = transportIconBtn("↶") {
            toast(Strings.tr("Hoàn tác (sẵn sàng khi gắn core)", "Undo (wired to core engine)"))
        }
        val redoBtn = transportIconBtn("↷") {
            toast(Strings.tr("Làm lại (sẵn sàng khi gắn core)", "Redo (wired to core engine)"))
        }
        aspectBtn = TextView(context).apply {
            text = project.aspect.id
            setTextColor(FlickyTheme.ACCENT_HI)
            textSize = 12f
            typeface = Typeface.MONOSPACE
            background = FlickyTheme.ripple(context, FlickyTheme.CARD, FlickyTheme.RADIUS_SM, FlickyTheme.BORDER, 1f)
            setPadding(dp(9), dp(6), dp(9), dp(6))
            layoutParams = LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                marginStart = dp(6)
            }
            setOnClickListener {
                project.aspect = project.aspect.next()
                text = project.aspect.id
                previewView.invalidate()
            }
            FlickyTheme.attachPressScale(this, 0.94f)
        }

        transport.addView(playBtn)
        transport.addView(timecodeLabel)
        transport.addView(snapBadge)
        transport.addView(undoBtn)
        transport.addView(redoBtn)
        transport.addView(aspectBtn)
        addView(transport, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        addDivider()

        // Studio Tool Panel Sheet (collapsible)
        toolSheetContainer = LinearLayout(context).apply {
            orientation = VERTICAL
            setBackgroundColor(FlickyTheme.PANEL)
            visibility = GONE
        }
        addView(toolSheetContainer, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))

        // Custom Canvas TimelineView
        timelineView = TimelineView(context).apply {
            setProject(project)
            markerTicks = smartMarkers.toList()
            onPlayheadChanged = { ticks ->
                playheadTicks = ticks
                updateTimecode()
                requestPreviewFrame()
                previewView.invalidate()
            }
            onSnapChanged = { snapped ->
                snapBadge.visibility = if (snapped) VISIBLE else INVISIBLE
            }
        }
        addView(timelineView, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(296)))

        addDivider()

        // Bottom Tool Strip
        val stripScroll = HorizontalScrollView(context).apply {
            setBackgroundColor(FlickyTheme.PANEL)
            isHorizontalScrollBarEnabled = false
        }
        val strip = LinearLayout(context).apply {
            orientation = HORIZONTAL
            setPadding(dp(8), dp(8), dp(8), dp(12))
        }
        val tools = listOf(
            "trim" to Pair("✂", Strings.tr("Cắt", "Trim")),
            "speed" to Pair("⚡", Strings.tr("Tốc độ", "Speed")),
            "color" to Pair("◐", Strings.tr("Màu", "Color")),
            "pro" to Pair("◆", Strings.tr("Pro+", "Pro+")),
            "fx" to Pair("✦", Strings.tr("FX", "FX")),
            "text" to Pair("T", Strings.tr("Chữ", "Text")),
            "sticker" to Pair("◈", Strings.tr("Nhãn dán", "Sticker")),
            "audio" to Pair("♪", Strings.tr("Âm thanh", "Audio")),
            "export" to Pair("⇧", Strings.tr("Xuất", "Export"))
        )
        tools.forEach { (id, meta) ->
            val toolAccent = when (id) {
                "trim" -> FlickyTheme.ACCENT_HI
                "speed" -> FlickyTheme.TRACK_TITLE
                "color" -> FlickyTheme.TRACK_LAYER
                "pro" -> FlickyTheme.ACCENT_HI
                "fx" -> FlickyTheme.TRACK_VIDEO
                "text" -> FlickyTheme.TRACK_TITLE
                "sticker" -> FlickyTheme.TRACK_LAYER
                "audio" -> FlickyTheme.TRACK_AUDIO
                "export" -> FlickyTheme.BACK
                else -> FlickyTheme.TEXT
            }
            val isExport = id == "export"
            val isPro = id == "pro"
            val btn = LinearLayout(context).apply {
                orientation = VERTICAL
                gravity = Gravity.CENTER
                background = when {
                    isExport -> FlickyTheme.rippleSpecular(
                        context,
                        FlickyTheme.ACCENT,
                        FlickyTheme.RADIUS_SM,
                        FlickyTheme.ACCENT_HI,
                        1f,
                        FlickyTheme.withAlpha(FlickyTheme.TEXT, 0.30f)
                    )
                    isPro -> FlickyTheme.rippleSpecular(
                        context,
                        FlickyTheme.ACCENT_SOFT,
                        FlickyTheme.RADIUS_SM,
                        FlickyTheme.withAlpha(FlickyTheme.ACCENT_HI, 0.65f),
                        1f,
                        FlickyTheme.withAlpha(FlickyTheme.ACCENT_HI, 0.45f)
                    )
                    else -> FlickyTheme.ripple(
                        context,
                        FlickyTheme.CARD,
                        FlickyTheme.RADIUS_SM,
                        FlickyTheme.BORDER,
                        1f
                    )
                }
                setPadding(dp(12), dp(7), dp(12), dp(7))
                layoutParams = LayoutParams(dp(68), ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    marginEnd = dp(6)
                }
                setOnClickListener {
                    if (isExport) {
                        onExportClick()
                    } else {
                        toggleToolSheet(id, meta.second)
                    }
                }
                FlickyTheme.attachPressScale(this, 0.94f)
            }
            val icon = TextView(context).apply {
                text = meta.first
                setTextColor(toolAccent)
                textSize = 15f
                typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            }
            val lbl = TextView(context).apply {
                text = meta.second
                setTextColor(
                    when {
                        isExport -> FlickyTheme.BACK
                        isPro -> FlickyTheme.ACCENT_HI
                        else -> FlickyTheme.TEXT_SUB
                    }
                )
                textSize = 10.5f
                if (isExport) typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            }
            btn.addView(icon)
            btn.addView(lbl)
            strip.addView(btn)
        }
        stripScroll.addView(strip)
        addView(stripScroll, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))

        updateTimecode()
        requestPreviewFrame(force = true)
    }

    private fun currentClip(): Clip? =
        project.clips.firstOrNull { playheadTicks in it.startTicks..it.endTicks }
            ?: project.clips.firstOrNull()

    private fun closeToolSheet() {
        activeTool = null
        val seq = ++sheetAnimSeq
        if (toolSheetContainer.visibility != VISIBLE) return
        toolSheetContainer.animate().cancel()
        toolSheetContainer.animate()
            .alpha(0f)
            .translationY(dpf(10f))
            .setDuration(120L)
            .setInterpolator(sheetInterpolator)
            .withEndAction {
                if (seq == sheetAnimSeq) {
                    toolSheetContainer.visibility = GONE
                    toolSheetContainer.alpha = 1f
                    toolSheetContainer.translationY = 0f
                }
            }
            .start()
    }

    private fun animateSheetIn() {
        sheetAnimSeq++
        toolSheetContainer.animate().cancel()
        toolSheetContainer.alpha = 0f
        toolSheetContainer.translationY = dpf(12f)
        toolSheetContainer.visibility = VISIBLE
        toolSheetContainer.animate()
            .alpha(1f)
            .translationY(0f)
            .setDuration(150L)
            .setInterpolator(sheetInterpolator)
            .start()
    }

    private fun toggleToolSheet(toolId: String, label: String) {
        if (activeTool == toolId) {
            closeToolSheet()
            return
        }
        activeTool = toolId
        toolSheetContainer.removeAllViews()
        toolSheetContainer.setPadding(dp(14), dp(10), dp(14), dp(10))

        val header = LinearLayout(context).apply {
            orientation = HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        val title = TextView(context).apply {
            text = if (toolId == "pro") Strings.tr("Pro / Màu+", "Pro / Color+") else label
            setTextColor(FlickyTheme.ACCENT_HI)
            textSize = 13f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            layoutParams = LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        val close = TextView(context).apply {
            text = "✕"
            setTextColor(FlickyTheme.DIM)
            textSize = 15f
            setPadding(dp(8), dp(2), dp(2), dp(2))
            setOnClickListener { closeToolSheet() }
        }
        header.addView(title)
        header.addView(close)
        toolSheetContainer.addView(header)

        when (toolId) {
            "speed" -> {
                val speeds = listOf("0.5×", "1.0×", "1.5×", "2.0×", "4.0×")
                toolSheetContainer.addView(quickChips(speeds) { s ->
                    toast("${Strings.tr("Tốc độ clip", "Clip speed")}: $s")
                })
            }
            "color" -> {
                val seek = SeekBar(context).apply {
                    max = 100
                    progress = 50
                }
                val hint = TextView(context).apply {
                    text = Strings.tr("Độ sáng / Tương phản / Bão hòa", "Exposure / Contrast / Saturation")
                    setTextColor(FlickyTheme.DIM)
                    textSize = 11.5f
                    setPadding(0, dp(4), 0, dp(4))
                }
                toolSheetContainer.addView(hint)
                toolSheetContainer.addView(seek)
            }
            "pro" -> {
                buildProPanel(toolSheetContainer)
            }
            "fx" -> {
                val presets = listOf("Bloom", "Vignette", "Grain", "Sharpen", "Blur", "VHS", "Glitch")
                toolSheetContainer.addView(quickChips(presets) { fx ->
                    toast("${Strings.tr("Đã chọn hiệu ứng", "Selected FX")}: $fx")
                })
            }
            "trim" -> {
                toolSheetContainer.addView(
                    quickChips(
                        listOf(
                            Strings.tr("Tách tại playhead", "Split at playhead"),
                            Strings.tr("Cắt trái", "Trim left"),
                            Strings.tr("Cắt phải", "Trim right")
                        )
                    ) { action ->
                        toast(action)
                    }
                )
            }
            "text" -> {
                toolSheetContainer.addView(
                    quickChips(
                        listOf(
                            Strings.tr("+ Tiêu đề", "+ Add Title"),
                            Strings.tr("+ Phụ đề SRT", "+ SRT Captions")
                        )
                    ) { action ->
                        toast(action)
                    }
                )
                toolSheetContainer.addView(sectionLabel(Strings.tr("Mẫu chữ nhanh", "Quick Text Presets")))
                val presetScroll = HorizontalScrollView(context).apply {
                    isHorizontalScrollBarEnabled = false
                    layoutParams = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                        topMargin = dp(4)
                    }
                }
                val presetRow = LinearLayout(context).apply { orientation = HORIZONTAL }
                val chipViews = mutableListOf<Pair<TextPreset, LinearLayout>>()
                fun refreshPresetHighlight() {
                    val activeId = selectedTextPreset?.id
                    chipViews.forEach { (preset, chip) ->
                        val isSelected = preset.id == activeId
                        chip.background = FlickyTheme.ripple(
                            context,
                            if (isSelected) FlickyTheme.ACCENT_SOFT else FlickyTheme.CARD,
                            FlickyTheme.RADIUS_SM,
                            if (isSelected) FlickyTheme.ACCENT_HI else FlickyTheme.BORDER,
                            1f
                        )
                    }
                }
                textPresets.forEach { preset ->
                    val chip = LinearLayout(context).apply {
                        orientation = HORIZONTAL
                        gravity = Gravity.CENTER_VERTICAL
                        setPadding(dp(10), dp(7), dp(11), dp(7))
                        layoutParams = LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                            marginEnd = dp(8)
                        }
                        setOnClickListener {
                            selectedTextPreset = preset
                            refreshPresetHighlight()
                            previewView.invalidate()
                            toast("${Strings.tr("Mẫu chữ", "Text preset")}: ${preset.label()}")
                        }
                        FlickyTheme.attachPressScale(this, 0.94f)
                    }
                    val swatch = View(context).apply {
                        background = FlickyTheme.rounded(
                            context,
                            preset.swatchColor,
                            FlickyTheme.RADIUS_PILL,
                            FlickyTheme.withAlpha(FlickyTheme.TEXT, 0.35f),
                            0.8f
                        )
                        layoutParams = LayoutParams(dp(10), dp(10)).apply {
                            marginEnd = dp(6)
                        }
                    }
                    val lbl = TextView(context).apply {
                        text = preset.label()
                        setTextColor(FlickyTheme.TEXT)
                        textSize = 11.5f
                        typeface = Typeface.create(
                            if (preset.serif) Typeface.SERIF else Typeface.DEFAULT,
                            when {
                                preset.bold && preset.italic -> Typeface.BOLD_ITALIC
                                preset.bold -> Typeface.BOLD
                                preset.italic -> Typeface.ITALIC
                                else -> Typeface.NORMAL
                            }
                        )
                    }
                    chip.addView(swatch)
                    chip.addView(lbl)
                    chipViews.add(preset to chip)
                    presetRow.addView(chip)
                }
                refreshPresetHighlight()
                presetScroll.addView(presetRow)
                toolSheetContainer.addView(presetScroll)

                val tip = FlickyTheme.tipCard(
                    context,
                    Strings.tr(
                        "Chọn mẫu để xem trước kiểu chữ trực tiếp trên khung hình.",
                        "Tap a preset to preview its typography live on the stage."
                    )
                ).apply {
                    layoutParams = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                        topMargin = dp(8)
                    }
                }
                toolSheetContainer.addView(tip)
            }
            "sticker" -> {
                toolSheetContainer.addView(
                    quickChips(listOf("★ Star", "🔥 Fire", "➜ Arrow", "✓ Check")) { s ->
                        toast("${Strings.tr("Đã thêm nhãn dán", "Sticker ready")}: $s")
                    }
                )
            }
            "audio" -> {
                val seek = SeekBar(context).apply {
                    max = 150
                    progress = 100
                }
                val hint = TextView(context).apply {
                    text = Strings.tr("Âm lượng chính: 100%", "Master volume: 100%")
                    setTextColor(FlickyTheme.DIM)
                    textSize = 11.5f
                    setPadding(0, dp(4), 0, dp(4))
                }
                seek.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                    override fun onProgressChanged(seekBar: SeekBar?, progress: Int, fromUser: Boolean) {
                        hint.text = Strings.tr("Âm lượng chính: $progress%", "Master volume: $progress%")
                    }
                    override fun onStartTrackingTouch(seekBar: SeekBar?) {}
                    override fun onStopTrackingTouch(seekBar: SeekBar?) {}
                })
                toolSheetContainer.addView(hint)
                toolSheetContainer.addView(seek)

                toolSheetContainer.addView(sectionLabel(Strings.tr("Công cụ thông minh", "Smart Tools")))

                val statusSlot = LinearLayout(context).apply {
                    orientation = VERTICAL
                    layoutParams = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                        topMargin = dp(8)
                    }
                }

                fun formatChapterTs(ticks: Long): String {
                    val totalSecs = ticks.coerceAtLeast(0L) / FlickyTime.TICKS_PER_SEC
                    val hours = totalSecs / 3600L
                    val minutes = (totalSecs % 3600L) / 60L
                    val seconds = totalSecs % 60L
                    return if (hours > 0L) {
                        String.format(java.util.Locale.US, "%d:%02d:%02d", hours, minutes, seconds)
                    } else {
                        String.format(java.util.Locale.US, "%02d:%02d", minutes, seconds)
                    }
                }

                fun buildChaptersPreview(): String {
                    if (smartMarkers.isEmpty()) return "00:00 Intro"
                    val sorted = smartMarkers.sorted()
                    val lines = mutableListOf<String>()
                    if (sorted.first() / FlickyTime.TICKS_PER_SEC > 0L) {
                        lines.add("00:00 Intro")
                    }
                    sorted.forEachIndexed { idx, t ->
                        lines.add("${formatChapterTs(t)} ${Strings.tr("Mốc", "Marker")} ${idx + 1}")
                    }
                    return lines.joinToString("\n")
                }

                fun updateSmartStatus(message: String, accent: Boolean = false) {
                    statusSlot.removeAllViews()
                    statusSlot.addView(FlickyTheme.tipCard(context, message, accent))
                }

                val defaultSummary = Strings.tr(
                    "Sẵn sàng: Cắt lặng · -14 LUFS · Hạ nhạc · ${smartMarkers.size} mốc",
                    "Ready: Silence Cut · -14 LUFS · Auto-Duck · ${smartMarkers.size} markers"
                )
                updateSmartStatus(defaultSummary, accent = loudnessNormalized || autoDuckEnabled)

                val smartScroll = HorizontalScrollView(context).apply {
                    isHorizontalScrollBarEnabled = false
                    layoutParams = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                        topMargin = dp(4)
                    }
                }
                val smartRow = LinearLayout(context).apply { orientation = HORIZONTAL }

                fun styleChip(tv: TextView, active: Boolean) {
                    tv.setTextColor(if (active) FlickyTheme.BACK else FlickyTheme.TEXT)
                    tv.typeface = if (active) Typeface.create(Typeface.DEFAULT, Typeface.BOLD) else Typeface.DEFAULT
                    tv.background = FlickyTheme.ripple(
                        context,
                        if (active) FlickyTheme.ACCENT else FlickyTheme.CARD,
                        FlickyTheme.RADIUS_SM,
                        if (active) FlickyTheme.ACCENT_HI else FlickyTheme.BORDER,
                        1f
                    )
                }

                fun makeSmartChip(label: String, active: Boolean = false, onClick: (TextView) -> Unit): TextView {
                    val tv = TextView(context).apply {
                        text = label
                        textSize = 11.5f
                        setPadding(dp(11), dp(7), dp(11), dp(7))
                        layoutParams = LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                            marginEnd = dp(8)
                        }
                        FlickyTheme.attachPressScale(this, 0.94f)
                    }
                    styleChip(tv, active)
                    tv.setOnClickListener { onClick(tv) }
                    return tv
                }

                smartRow.addView(
                    makeSmartChip(Strings.tr("Cắt lặng", "Auto Cut Silence")) {
                        val msg = Strings.tr(
                            "Cắt lặng ngoại tuyến: mở -34 dB / đóng -40 dB, gộp khoảng nghỉ <400 ms, đệm 80 ms.",
                            "Offline hysteresis preset: open -34 dB / close -40 dB, merge <400 ms gaps, 80 ms pad."
                        )
                        updateSmartStatus(msg, accent = true)
                        toast(msg)
                    }
                )
                smartRow.addView(
                    makeSmartChip(Strings.tr("Chuẩn hóa -14 LUFS", "Normalize -14 LUFS"), active = loudnessNormalized) { tv ->
                        loudnessNormalized = !loudnessNormalized
                        styleChip(tv, loudnessNormalized)
                        val msg = if (loudnessNormalized) {
                            Strings.tr("Đã bật chuẩn hóa -14 LUFS (trần đỉnh -1.0 dBTP)", "Normalize -14 LUFS ON (-1.0 dBTP ceiling)")
                        } else {
                            Strings.tr("Đã tắt chuẩn hóa -14 LUFS", "Normalize -14 LUFS OFF")
                        }
                        updateSmartStatus(msg, accent = loudnessNormalized || autoDuckEnabled)
                        toast(msg)
                    }
                )
                smartRow.addView(
                    makeSmartChip(Strings.tr("Tự hạ nhạc", "Auto-Duck Music"), active = autoDuckEnabled) { tv ->
                        autoDuckEnabled = !autoDuckEnabled
                        styleChip(tv, autoDuckEnabled)
                        val msg = if (autoDuckEnabled) {
                            Strings.tr("Đã bật tự hạ nhạc nền khi có giọng nói (-12 dB)", "Auto-Duck Music ON (-12 dB on voice)")
                        } else {
                            Strings.tr("Đã tắt tự hạ nhạc nền", "Auto-Duck Music OFF")
                        }
                        updateSmartStatus(msg, accent = loudnessNormalized || autoDuckEnabled)
                        toast(msg)
                    }
                )
                smartRow.addView(
                    makeSmartChip(Strings.tr("+ Mốc", "+ Marker")) {
                        smartMarkers.add(playheadTicks.coerceAtLeast(0L))
                        smartMarkers.sort()
                        timelineView.markerTicks = smartMarkers.toList()
                        val ts = formatChapterTs(playheadTicks)
                        val msg = Strings.tr(
                            "Đã thêm mốc tại $ts (${smartMarkers.size} mốc)",
                            "Added marker at $ts (${smartMarkers.size} total)"
                        )
                        updateSmartStatus(msg, accent = true)
                        toast(msg)
                    }
                )
                smartRow.addView(
                    makeSmartChip(Strings.tr("Xuất chương", "Chapters")) {
                        val preview = buildChaptersPreview()
                        val headerLine = Strings.tr("Xem trước chương:", "Chapters preview:")
                        updateSmartStatus("$headerLine\n$preview", accent = true)
                        toast("$headerLine ${preview.replace("\n", " · ")}")
                    }
                )

                smartScroll.addView(smartRow)
                toolSheetContainer.addView(smartScroll)
                toolSheetContainer.addView(statusSlot)
            }
        }
        addDividerInto(toolSheetContainer)
        animateSheetIn()
    }

    private fun buildProPanel(parent: LinearLayout) {
        val clip = currentClip()
        if (clip == null) {
            parent.addView(TextView(context).apply {
                text = Strings.tr("Chưa có clip trên timeline.", "No clip on timeline yet.")
                setTextColor(FlickyTheme.DIM)
                textSize = 12f
                setPadding(0, dp(8), 0, dp(4))
            })
            return
        }

        val statusView = TextView(context).apply {
            setTextColor(FlickyTheme.ACCENT_HI)
            textSize = 11f
            typeface = Typeface.MONOSPACE
            background = FlickyTheme.rounded(context, FlickyTheme.withAlpha(FlickyTheme.ACCENT, 0.12f), 5f, FlickyTheme.withAlpha(FlickyTheme.ACCENT, 0.35f), 1f)
            setPadding(dp(8), dp(5), dp(8), dp(5))
            layoutParams = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(6)
                bottomMargin = dp(4)
            }
        }

        fun syncStatus() {
            statusView.text = "${clip.label} · ${clip.pro.summary()}"
            previewView.invalidate()
        }

        fun rebuildPanel() {
            parent.removeAllViews()
            val header = LinearLayout(context).apply {
                orientation = HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
            header.addView(TextView(context).apply {
                text = Strings.tr("Pro / Màu+", "Pro / Color+")
                setTextColor(FlickyTheme.ACCENT_HI)
                textSize = 13f
                typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
                layoutParams = LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            })
            header.addView(TextView(context).apply {
                text = "✕"
                setTextColor(FlickyTheme.DIM)
                textSize = 15f
                setPadding(dp(8), dp(2), dp(2), dp(2))
                setOnClickListener { closeToolSheet() }
            })
            parent.addView(header)
            buildProPanel(parent)
            addDividerInto(parent)
        }

        syncStatus()
        parent.addView(statusView)

        val scroll = ScrollView(context).apply {
            isVerticalScrollBarEnabled = true
            layoutParams = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(220))
        }
        val body = LinearLayout(context).apply {
            orientation = VERTICAL
            setPadding(0, dp(2), 0, dp(6))
        }

        // 1. Blend Mode
        body.addView(sectionLabel(Strings.tr("Chế độ hòa trộn", "Blend Mode")))
        val blendItems = BlendMode.values().map { it.id to it.label() }
        body.addView(selectableChips(blendItems, clip.pro.blend.id) { selectedId ->
            val mode = BlendMode.fromId(selectedId)
            clip.pro.blend = mode
            syncStatus()
            toast("${Strings.tr("Hòa trộn", "Blend")}: ${mode.label()}")
            rebuildPanel()
        })

        // 2. Mask
        body.addView(sectionLabel(Strings.tr("Mặt nạ", "Mask")))
        val activeMaskId = clip.pro.mask?.kind?.id ?: "none"
        val maskItems = listOf(
            "none" to Strings.tr("Không", "None"),
            MaskKind.LINEAR.id to MaskKind.LINEAR.label(),
            MaskKind.RECT.id to MaskKind.RECT.label(),
            MaskKind.CIRCLE.id to MaskKind.CIRCLE.label()
        )
        body.addView(selectableChips(maskItems, activeMaskId) { selectedId ->
            val kind = MaskKind.fromId(selectedId)
            clip.pro.mask = if (kind == null) {
                null
            } else {
                val existing = clip.pro.mask
                existing?.copy(kind = kind) ?: MaskSpec(kind = kind)
            }
            syncStatus()
            toast("${Strings.tr("Mặt nạ", "Mask")}: ${kind?.label() ?: Strings.tr("Không", "None")}")
            rebuildPanel()
        })

        clip.pro.mask?.let { maskSpec ->
            val maskControls = LinearLayout(context).apply {
                orientation = HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                layoutParams = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    topMargin = dp(6)
                }
            }
            val invertChip = TextView(context).apply {
                text = Strings.tr("Đảo ngược", "Invert")
                textSize = 11.5f
                setTextColor(if (maskSpec.invert) FlickyTheme.BACK else FlickyTheme.TEXT)
                typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
                background = FlickyTheme.ripple(
                    context,
                    if (maskSpec.invert) FlickyTheme.ACCENT else FlickyTheme.CARD,
                    FlickyTheme.RADIUS_SM,
                    if (maskSpec.invert) FlickyTheme.ACCENT_HI else FlickyTheme.BORDER,
                    1f
                )
                setPadding(dp(10), dp(6), dp(10), dp(6))
                layoutParams = LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    marginEnd = dp(10)
                }
                setOnClickListener {
                    maskSpec.invert = !maskSpec.invert
                    syncStatus()
                    toast("${Strings.tr("Đảo mặt nạ", "Mask invert")}: ${if (maskSpec.invert) "ON" else "OFF"}")
                    rebuildPanel()
                }
            }
            maskControls.addView(invertChip)
            maskControls.addView(labeledSlider(
                label = Strings.tr("Độ mờ biên", "Feather"),
                min = 0,
                max = 100,
                value = maskSpec.feather,
                suffix = "%"
            ) { v ->
                maskSpec.feather = v
                syncStatus()
            }, LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            body.addView(maskControls)
        }

        // 3. Chroma Key
        body.addView(sectionLabel(Strings.tr("Tách phông (Chroma Key)", "Chroma Key")))
        val chromaEnabled = clip.pro.chroma != null
        val chromaItems = listOf(
            "off" to Strings.tr("Tắt", "Off"),
            "on" to Strings.tr("Phông xanh", "Green Screen")
        )
        body.addView(selectableChips(chromaItems, if (chromaEnabled) "on" else "off") { selectedId ->
            clip.pro.chroma = if (selectedId == "on") {
                clip.pro.chroma ?: ChromaKeySpec()
            } else {
                null
            }
            syncStatus()
            toast("${Strings.tr("Tách phông", "Chroma Key")}: ${if (selectedId == "on") "ON" else "OFF"}")
            rebuildPanel()
        })

        clip.pro.chroma?.let { ck ->
            body.addView(labeledSlider(Strings.tr("Độ tương đồng", "Similarity"), 1, 100, ck.similarity, "%") { v ->
                ck.similarity = v
                syncStatus()
            })
            body.addView(labeledSlider(Strings.tr("Độ mịn biên", "Smoothness"), 0, 100, ck.smoothness, "%") { v ->
                ck.smoothness = v
                syncStatus()
            })
            body.addView(labeledSlider(Strings.tr("Khử ám xanh", "Spill"), 0, 100, ck.spill, "%") { v ->
                ck.spill = v
                syncStatus()
            })
        }

        // 4. Speed Ramp
        body.addView(sectionLabel(Strings.tr("Đường cong tốc độ", "Speed Ramp")))
        val activeRampId = (clip.pro.speedRamp ?: SpeedRampPreset.LINEAR).id
        val rampItems = SpeedRampPreset.values().map { it.id to it.label() }
        body.addView(selectableChips(rampItems, activeRampId) { selectedId ->
            val preset = SpeedRampPreset.fromId(selectedId) ?: SpeedRampPreset.LINEAR
            clip.pro.speedRamp = if (preset == SpeedRampPreset.LINEAR) null else preset
            syncStatus()
            toast("${Strings.tr("Đường cong tốc độ", "Speed Ramp")}: ${preset.label()}")
            rebuildPanel()
        })

        scroll.addView(body)
        parent.addView(scroll)
    }

    private fun sectionLabel(text: String): TextView = TextView(context).apply {
        this.text = text
        setTextColor(FlickyTheme.DIM)
        textSize = 11f
        typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        setPadding(0, dp(8), 0, dp(2))
    }

    private fun labeledSlider(
        label: String,
        min: Int,
        max: Int,
        value: Int,
        suffix: String,
        onChange: (Int) -> Unit
    ): LinearLayout {
        val box = LinearLayout(context).apply {
            orientation = VERTICAL
            layoutParams = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(4)
            }
        }
        val tv = TextView(context).apply {
            text = "$label: $value$suffix"
            setTextColor(FlickyTheme.TEXT)
            textSize = 11f
        }
        val seek = SeekBar(context).apply {
            this.max = (max - min).coerceAtLeast(1)
            progress = (value - min).coerceIn(0, this.max)
            val accentTint = ColorStateList.valueOf(FlickyTheme.ACCENT)
            val trackTint = ColorStateList.valueOf(FlickyTheme.BORDER)
            progressTintList = accentTint
            thumbTintList = accentTint
            progressBackgroundTintList = trackTint
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(seekBar: SeekBar?, p: Int, fromUser: Boolean) {
                    val v = min + p
                    tv.text = "$label: $v$suffix"
                    if (fromUser) onChange(v)
                }
                override fun onStartTrackingTouch(seekBar: SeekBar?) {}
                override fun onStopTrackingTouch(seekBar: SeekBar?) {}
            })
        }
        box.addView(tv)
        box.addView(seek)
        return box
    }

    private fun selectableChips(
        items: List<Pair<String, String>>,
        selectedId: String,
        onPick: (String) -> Unit
    ): HorizontalScrollView {
        val scroll = HorizontalScrollView(context).apply {
            isHorizontalScrollBarEnabled = false
            layoutParams = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(4)
            }
        }
        val row = LinearLayout(context).apply { orientation = HORIZONTAL }
        items.forEach { (id, label) ->
            val selected = id == selectedId
            val tv = TextView(context).apply {
                text = label
                setTextColor(if (selected) FlickyTheme.BACK else FlickyTheme.TEXT)
                textSize = 11.5f
                typeface = if (selected) Typeface.create(Typeface.DEFAULT, Typeface.BOLD) else Typeface.DEFAULT
                background = FlickyTheme.ripple(
                    context,
                    if (selected) FlickyTheme.ACCENT else FlickyTheme.CARD,
                    FlickyTheme.RADIUS_SM,
                    if (selected) FlickyTheme.ACCENT_HI else FlickyTheme.BORDER,
                    1f
                )
                setPadding(dp(11), dp(6), dp(11), dp(6))
                layoutParams = LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    marginEnd = dp(6)
                }
                setOnClickListener { onPick(id) }
            }
            row.addView(tv)
        }
        scroll.addView(row)
        return scroll
    }

    private fun quickChips(labels: List<String>, onPick: (String) -> Unit): HorizontalScrollView {
        val scroll = HorizontalScrollView(context).apply {
            isHorizontalScrollBarEnabled = false
            layoutParams = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(8)
            }
        }
        val row = LinearLayout(context).apply { orientation = HORIZONTAL }
        labels.forEach { label ->
            val tv = TextView(context).apply {
                text = label
                setTextColor(FlickyTheme.TEXT)
                textSize = 12f
                background = FlickyTheme.ripple(context, FlickyTheme.CARD, FlickyTheme.RADIUS_SM, FlickyTheme.BORDER, 1f)
                setPadding(dp(12), dp(7), dp(12), dp(7))
                layoutParams = LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    marginEnd = dp(8)
                }
                setOnClickListener { onPick(label) }
            }
            row.addView(tv)
        }
        scroll.addView(row)
        return scroll
    }

    private fun transportIconBtn(symbol: String, onClick: () -> Unit): TextView = TextView(context).apply {
        text = symbol
        setTextColor(FlickyTheme.TEXT)
        textSize = 16f
        gravity = Gravity.CENTER
        background = FlickyTheme.ripple(context, FlickyTheme.CARD, FlickyTheme.RADIUS_SM, FlickyTheme.BORDER, 1f)
        layoutParams = LayoutParams(dp(34), dp(32)).apply { marginStart = dp(4) }
        setOnClickListener { onClick() }
        FlickyTheme.attachPressScale(this, 0.92f)
    }

    private fun addDivider() {
        addView(View(context).apply {
            setBackgroundColor(FlickyTheme.BORDER)
        }, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1)))
    }

    private fun addDividerInto(parent: LinearLayout) {
        parent.addView(View(context).apply {
            setBackgroundColor(FlickyTheme.BORDER)
        }, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1)).apply { topMargin = dp(10) })
    }

    private fun setPlaying(value: Boolean) {
        playing = value
        playBtn.text = if (playing) "❚❚" else "▶"
        if (playing) {
            lastFrameNs = System.nanoTime()
            handler.removeCallbacks(tickRunnable)
            handler.post(tickRunnable)
        } else {
            handler.removeCallbacks(tickRunnable)
        }
    }

    private fun updateTimecode() {
        val cur = FlickyTime.formatTimecode(playheadTicks)
        val total = FlickyTime.formatTimecode(project.durationTicks())
        timecodeLabel.text = "$cur / $total"
    }

    private fun toast(msg: String) {
        Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
    }

    /**
     * Called by [MainActivity] once background [MediaHelper.probe] completes so timeline
     * duration, clip metadata, and preview frame refresh with real values.
     */
    fun onMediaMetadataUpdated() {
        timelineView.setProject(project)
        updateTimecode()
        requestPreviewFrame(force = true)
        previewView.invalidate()
    }

    private fun resolveMediaForClip(clip: Clip?): MediaItem? {
        if (clip == null) return null
        return project.media.firstOrNull { it.id == clip.mediaId }
    }

    private fun isLocalUri(path: String): Boolean =
        path.startsWith("content://") || path.startsWith("file://")

    private fun requestPreviewFrame(force: Boolean = false) {
        val clip = project.clips.firstOrNull { playheadTicks in it.startTicks..it.endTicks }
        val media = resolveMediaForClip(clip)
        if (clip == null || media == null || !isLocalUri(media.path)) {
            if (currentPreviewBitmap != null || currentPreviewKey != null) {
                activeFrameRequestId++
                currentPreviewBitmap = null
                currentPreviewKey = null
                previewView.invalidate()
            }
            return
        }

        val localMs = ((playheadTicks - clip.startTicks).coerceAtLeast(0L) / 10_000L)
        val bucketMs = if (media.isStill) 0L else (localMs / 250L) * 250L
        val key = "${media.path}@$bucketMs"
        if (!force && key == currentPreviewKey) return

        val cached = frameCache.get(key)
        if (cached != null && !cached.isRecycled) {
            activeFrameRequestId++
            currentPreviewKey = key
            currentPreviewBitmap = cached
            previewView.invalidate()
            return
        }

        val reqId = ++activeFrameRequestId
        currentPreviewKey = key
        val appCtx = context.applicationContext
        val uri = runCatching { Uri.parse(media.path) }.getOrNull() ?: return

        if (frameExecutor.isShutdown) return
        frameExecutor.execute {
            if (reqId != activeFrameRequestId) return@execute
            val bmp = MediaHelper.extractFrame(appCtx, uri, timeMs = bucketMs, maxSide = 720)
            if (bmp != null) {
                frameCache.put(key, bmp)
                handler.post {
                    if (reqId == activeFrameRequestId) {
                        currentPreviewBitmap = bmp
                        previewView.invalidate()
                    }
                }
            }
        }
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        setPlaying(false)
        activeFrameRequestId++
        frameExecutor.shutdownNow()
    }

    private inner class PreviewStageView(context: Context) : View(context) {
        private val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = FlickyTheme.BACK }
        private val stageFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = FlickyTheme.SURFACE_LO }
        private val stageBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = FlickyTheme.BORDER_HI
            style = Paint.Style.STROKE
            strokeWidth = dpf(1.5f)
        }
        private val bitmapPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        private val badgeScrimPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = 0xB8090B0E.toInt()
            style = Paint.Style.FILL
        }
        private val safePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = FlickyTheme.withAlpha(FlickyTheme.TRACK_VIDEO, 0.40f)
            style = Paint.Style.STROKE
            strokeWidth = dpf(1f)
            pathEffect = DashPathEffect(floatArrayOf(dpf(6f), dpf(5f)), 0f)
        }
        private val titlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = FlickyTheme.TEXT
            textSize = dpf(15f)
            textAlign = Paint.Align.CENTER
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        private val subPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = FlickyTheme.DIM
            textSize = dpf(11.5f)
            textAlign = Paint.Align.CENTER
            typeface = Typeface.MONOSPACE
        }
        private val metaBadgePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = FlickyTheme.TEXT
            textSize = dpf(10.5f)
            textAlign = Paint.Align.CENTER
            typeface = Typeface.MONOSPACE
        }
        private val accentPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = FlickyTheme.ACCENT_HI
            textSize = dpf(11f)
            textAlign = Paint.Align.CENTER
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        private val presetTitlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = FlickyTheme.TEXT
            textSize = dpf(15f)
            textAlign = Paint.Align.CENTER
        }
        private val presetBgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.FILL
        }
        private val presetPillRect = RectF()
        private val frameRect = RectF()
        private val safeRect = RectF()
        private val imageDstRect = RectF()
        private val badgeRect = RectF()
        private val clipPath = Path()

        private fun drawScrimPill(canvas: Canvas, text: String, cx: Float, baselineY: Float, paint: Paint) {
            val tw = paint.measureText(text)
            val fm = paint.fontMetrics
            val padX = dpf(8f)
            val padY = dpf(3f)
            badgeRect.set(
                cx - tw * 0.5f - padX,
                baselineY + fm.ascent - padY,
                cx + tw * 0.5f + padX,
                baselineY + fm.descent + padY
            )
            canvas.drawRoundRect(badgeRect, dpf(5f), dpf(5f), badgeScrimPaint)
            canvas.drawText(text, cx, baselineY, paint)
        }

        override fun onDraw(canvas: Canvas) {
            super.onDraw(canvas)
            canvas.drawRect(0f, 0f, width.toFloat(), height.toFloat(), bgPaint)

            val pad = dpf(18f)
            val maxW = (width - pad * 2f).coerceAtLeast(10f)
            val maxH = (height - pad * 2f).coerceAtLeast(10f)
            val ratio = project.aspect.ratioW / project.aspect.ratioH
            var fw = maxW
            var fh = fw / ratio
            if (fh > maxH) {
                fh = maxH
                fw = fh * ratio
            }
            val left = (width - fw) * 0.5f
            val top = (height - fh) * 0.5f
            val cornerR = dpf(6f)
            frameRect.set(left, top, left + fw, top + fh)

            canvas.drawRoundRect(frameRect, cornerR, cornerR, stageFillPaint)

            val activeClip = project.clips.firstOrNull { playheadTicks in it.startTicks..it.endTicks }
            val activeMedia = resolveMediaForClip(activeClip)
            val activeTitle = project.titles.firstOrNull { playheadTicks in it.startTicks..it.endTicks }
            val bmp = currentPreviewBitmap?.takeIf { !it.isRecycled && activeClip != null }

            if (bmp != null) {
                clipPath.reset()
                clipPath.addRoundRect(frameRect, cornerR, cornerR, Path.Direction.CW)
                canvas.save()
                canvas.clipPath(clipPath)

                val bw = bmp.width.toFloat().coerceAtLeast(1f)
                val bh = bmp.height.toFloat().coerceAtLeast(1f)
                val scale = minOf(fw / bw, fh / bh)
                val dw = bw * scale
                val dh = bh * scale
                val dx = frameRect.left + (fw - dw) * 0.5f
                val dy = frameRect.top + (fh - dh) * 0.5f
                imageDstRect.set(dx, dy, dx + dw, dy + dh)
                canvas.drawBitmap(bmp, null, imageDstRect, bitmapPaint)
                canvas.restore()
            }

            canvas.drawRoundRect(frameRect, cornerR, cornerR, stageBorderPaint)

            // Safe area guide (inner frame)
            val insetX = fw * 0.06f
            val insetY = fh * 0.06f
            safeRect.set(left + insetX, top + insetY, left + fw - insetX, top + fh - insetY)
            canvas.drawRect(safeRect, safePaint)

            val cx = frameRect.centerX()
            val cy = frameRect.centerY()

            val topLabel = "${project.aspect.id} · ${Strings.tr("Khung an toàn", "Safe Area")}"
            if (bmp != null) {
                drawScrimPill(canvas, topLabel, cx, top + insetY + dpf(16f), accentPaint)
                val dimStr = if (activeMedia != null && activeMedia.width > 0 && activeMedia.height > 0) {
                    "${activeMedia.width}×${activeMedia.height} · "
                } else {
                    ""
                }
                val bottomMeta = "${dimStr}${FlickyTime.formatTimecode(playheadTicks)}"
                val metaY = if (activeTitle != null) {
                    frameRect.bottom - insetY - dpf(38f)
                } else {
                    frameRect.bottom - insetY - dpf(10f)
                }
                drawScrimPill(canvas, bottomMeta, cx, metaY, metaBadgePaint)
            } else {
                canvas.drawText(topLabel, cx, top + insetY + dpf(16f), accentPaint)
                canvas.drawText(
                    activeClip?.label ?: Strings.tr("Khoảng trống timeline", "Empty timeline gap"),
                    cx,
                    cy - dpf(4f),
                    titlePaint
                )
                val subText = if (activeMedia != null && activeMedia.width > 0 && activeMedia.height > 0) {
                    "${activeMedia.width}×${activeMedia.height} · ${FlickyTime.formatTimecode(playheadTicks)}"
                } else {
                    FlickyTime.formatTimecode(playheadTicks)
                }
                canvas.drawText(subText, cx, cy + dpf(16f), subPaint)
            }

            if (activeClip != null && !activeClip.pro.isDefault()) {
                val proText = "◆ ${activeClip.pro.summary()}"
                if (bmp != null) {
                    drawScrimPill(canvas, proText, cx, top + insetY + dpf(36f), accentPaint)
                } else {
                    canvas.drawText(proText, cx, cy + dpf(34f), accentPaint)
                }
            }

            if (activeTitle != null) {
                val preset = selectedTextPreset
                val ty = frameRect.bottom - insetY - dpf(12f)
                if (preset == null) {
                    canvas.drawText(activeTitle.text, cx, ty, titlePaint)
                } else {
                    presetTitlePaint.color = preset.textColor
                    presetTitlePaint.typeface = Typeface.create(
                        if (preset.serif) Typeface.SERIF else Typeface.DEFAULT,
                        when {
                            preset.bold && preset.italic -> Typeface.BOLD_ITALIC
                            preset.bold -> Typeface.BOLD
                            preset.italic -> Typeface.ITALIC
                            else -> Typeface.NORMAL
                        }
                    )
                    if (preset.glowColor != null) {
                        presetTitlePaint.setShadowLayer(dpf(8f), 0f, 0f, preset.glowColor)
                    } else {
                        presetTitlePaint.setShadowLayer(dpf(2f), 0f, dpf(1.5f), 0xCC000000.toInt())
                    }
                    preset.bgColor?.let { bg ->
                        val tw = presetTitlePaint.measureText(activeTitle.text)
                        val fm = presetTitlePaint.fontMetrics
                        val padX = dpf(10f)
                        val padY = dpf(4f)
                        presetPillRect.set(
                            cx - tw * 0.5f - padX,
                            ty + fm.ascent - padY,
                            cx + tw * 0.5f + padX,
                            ty + fm.descent + padY
                        )
                        presetBgPaint.color = bg
                        canvas.drawRoundRect(presetPillRect, dpf(6f), dpf(6f), presetBgPaint)
                    }
                    canvas.drawText(activeTitle.text, cx, ty, presetTitlePaint)
                    presetTitlePaint.clearShadowLayer()
                }
            }
        }
    }
}
