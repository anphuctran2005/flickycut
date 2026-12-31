package app.flickycut

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.SeekBar
import android.widget.TextView
import android.widget.Toast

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

    private var playheadTicks: Long = 0L
    private var playing: Boolean = false
    private var activeTool: String? = null

    private val handler = Handler(Looper.getMainLooper())
    private var lastFrameNs: Long = 0L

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
        }
        val exportTopBtn = TextView(context).apply {
            text = Strings.tr("Xuất", "Export")
            setTextColor(FlickyTheme.BACK)
            textSize = 12.5f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            background = FlickyTheme.ripple(context, FlickyTheme.ACCENT, FlickyTheme.RADIUS_SM)
            setPadding(dp(12), dp(7), dp(12), dp(7))
            setOnClickListener { onExportClick() }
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
            onPlayheadChanged = { ticks ->
                playheadTicks = ticks
                updateTimecode()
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
            "fx" to Pair("✦", Strings.tr("FX", "FX")),
            "text" to Pair("T", Strings.tr("Chữ", "Text")),
            "sticker" to Pair("◈", Strings.tr("Sticker", "Sticker")),
            "audio" to Pair("♪", Strings.tr("Âm thanh", "Audio")),
            "export" to Pair("⇧", Strings.tr("Xuất", "Export"))
        )
        tools.forEach { (id, meta) ->
            val btn = LinearLayout(context).apply {
                orientation = VERTICAL
                gravity = Gravity.CENTER
                background = FlickyTheme.ripple(
                    context,
                    if (id == "export") FlickyTheme.withAlpha(FlickyTheme.ACCENT, 0.16f) else FlickyTheme.CARD,
                    FlickyTheme.RADIUS_SM,
                    if (id == "export") FlickyTheme.ACCENT else FlickyTheme.BORDER,
                    1f
                )
                setPadding(dp(12), dp(7), dp(12), dp(7))
                layoutParams = LayoutParams(dp(68), ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    marginEnd = dp(6)
                }
                setOnClickListener {
                    if (id == "export") {
                        onExportClick()
                    } else {
                        toggleToolSheet(id, meta.second)
                    }
                }
            }
            val icon = TextView(context).apply {
                text = meta.first
                setTextColor(if (id == "export") FlickyTheme.ACCENT_HI else FlickyTheme.TEXT)
                textSize = 15f
                typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            }
            val lbl = TextView(context).apply {
                text = meta.second
                setTextColor(if (id == "export") FlickyTheme.ACCENT_HI else FlickyTheme.DIM)
                textSize = 10.5f
            }
            btn.addView(icon)
            btn.addView(lbl)
            strip.addView(btn)
        }
        stripScroll.addView(strip)
        addView(stripScroll, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))

        updateTimecode()
    }

    private fun toggleToolSheet(toolId: String, label: String) {
        if (activeTool == toolId) {
            activeTool = null
            toolSheetContainer.visibility = GONE
            return
        }
        activeTool = toolId
        toolSheetContainer.removeAllViews()
        toolSheetContainer.visibility = VISIBLE
        toolSheetContainer.setPadding(dp(14), dp(10), dp(14), dp(10))

        val header = LinearLayout(context).apply {
            orientation = HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        val title = TextView(context).apply {
            text = label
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
            setOnClickListener {
                activeTool = null
                toolSheetContainer.visibility = GONE
            }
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
            }
            "sticker" -> {
                toolSheetContainer.addView(
                    quickChips(listOf("★ Star", "🔥 Fire", "➜ Arrow", "✓ Check")) { s ->
                        toast("${Strings.tr("Đã thêm sticker", "Sticker ready")}: $s")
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
            }
        }
        addDividerInto(toolSheetContainer)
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

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        setPlaying(false)
    }

    private inner class PreviewStageView(context: Context) : View(context) {
        private val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF0A0B0D.toInt() }
        private val stageFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF171A1E.toInt() }
        private val stageBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = FlickyTheme.BORDER
            style = Paint.Style.STROKE
            strokeWidth = dpf(1.5f)
        }
        private val safePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = FlickyTheme.withAlpha(FlickyTheme.ACCENT_HI, 0.35f)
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
        private val accentPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = FlickyTheme.ACCENT_HI
            textSize = dpf(11f)
            textAlign = Paint.Align.CENTER
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        private val frameRect = RectF()
        private val safeRect = RectF()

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
            frameRect.set(left, top, left + fw, top + fh)

            canvas.drawRoundRect(frameRect, dpf(6f), dpf(6f), stageFillPaint)
            canvas.drawRoundRect(frameRect, dpf(6f), dpf(6f), stageBorderPaint)

            // Safe area guide (90% inner frame)
            val insetX = fw * 0.06f
            val insetY = fh * 0.06f
            safeRect.set(left + insetX, top + insetY, left + fw - insetX, top + fh - insetY)
            canvas.drawRect(safeRect, safePaint)

            val activeClip = project.clips.firstOrNull { playheadTicks in it.startTicks..it.endTicks }
            val activeTitle = project.titles.firstOrNull { playheadTicks in it.startTicks..it.endTicks }
            val cx = frameRect.centerX()
            val cy = frameRect.centerY()

            canvas.drawText(
                "${project.aspect.id} · ${Strings.tr("Khung an toàn", "Safe Area")}",
                cx,
                top + insetY + dpf(16f),
                accentPaint
            )

            canvas.drawText(
                activeClip?.label ?: Strings.tr("Khoảng trống timeline", "Empty timeline gap"),
                cx,
                cy - dpf(4f),
                titlePaint
            )
            canvas.drawText(
                FlickyTime.formatTimecode(playheadTicks),
                cx,
                cy + dpf(16f),
                subPaint
            )

            if (activeTitle != null) {
                canvas.drawText(
                    activeTitle.text,
                    cx,
                    frameRect.bottom - insetY - dpf(10f),
                    titlePaint
                )
            }
        }
    }
}
