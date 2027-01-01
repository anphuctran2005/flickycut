package app.flickycut

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.roundToLong
import kotlin.math.sin

/**
 * Touch-friendly custom Canvas timeline mirroring FlickyCut's multi-lane studio layout:
 * - Time ruler with scrubbable playhead
 * - 1 Video lane (V1)
 * - 4 Overlay lanes (O1..O4)
 * - 3 Title lanes (T1..T3)
 * - 4 Audio lanes (A1..A4)
 * Supports horizontal scroll, pinch-to-zoom, tap/drag scrubbing, and visual snap guide line.
 */
class TimelineView(context: Context) : View(context) {

    var onPlayheadChanged: ((Long) -> Unit)? = null
    var onSnapChanged: ((Boolean) -> Unit)? = null

    var markerTicks: List<Long> = emptyList()
        set(value) {
            field = value
            invalidate()
        }

    private var project: FlickyProject = FlickyProject.createStarter(Aspect.WIDE, "Demo")
    private var playheadTicks: Long = 0L
    private var snapTicks: Long? = null

    private var pxPerSec: Float = dpf(58f)
    private val minPxPerSec: Float = dpf(24f)
    private val maxPxPerSec: Float = dpf(260f)
    private var scrollPx: Float = 0f

    private val headerWidth: Float = dpf(38f)
    private val rulerHeight: Float = dpf(26f)
    private val videoLaneHeight: Float = dpf(42f)
    private val overlayLaneHeight: Float = dpf(22f)
    private val titleLaneHeight: Float = dpf(22f)
    private val audioLaneHeight: Float = dpf(24f)
    private val laneGap: Float = dpf(3f)

    private var draggingMode: DragMode = DragMode.NONE
    private var lastTouchX: Float = 0f
    private var downX: Float = 0f
    private var movedBeyondSlop: Boolean = false

    private enum class DragMode { NONE, SCRUB, SCROLL }

    private val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = FlickyTheme.BACK }
    private val headerBgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = FlickyTheme.PANEL }
    private val headerBarPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val rulerBgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = FlickyTheme.PANEL }
    private val laneBgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = FlickyTheme.SURFACE_LO }
    private val dividerPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.BORDER
        strokeWidth = dpf(1f)
    }
    private val tickPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.TEXT_SUB
        strokeWidth = dpf(1f)
    }
    private val minorTickPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.withAlpha(FlickyTheme.DIM, 0.60f)
        strokeWidth = dpf(1f)
    }
    private val subTickPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.withAlpha(FlickyTheme.DIM, 0.30f)
        strokeWidth = dpf(0.85f)
    }
    private val rulerTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.TEXT_SUB
        textSize = dpf(10f)
        typeface = Typeface.MONOSPACE
    }
    private val laneLabelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.TEXT_SUB
        textSize = dpf(9.5f)
        typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        textAlign = Paint.Align.CENTER
    }
    private val itemFillPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val itemStrokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = dpf(1.25f)
    }
    private val itemTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.TEXT
        textSize = dpf(10f)
        typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
    }
    private val waveformPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.withAlpha(FlickyTheme.TRACK_AUDIO, 0.72f)
        strokeWidth = dpf(1.25f)
    }
    private val playheadPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.ACCENT
        strokeWidth = dpf(2.2f)
    }
    private val playheadCapPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.ACCENT_HI
        style = Paint.Style.FILL
    }
    private val playheadCapStrokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.BACK
        style = Paint.Style.STROKE
        strokeWidth = dpf(1f)
    }
    private val snapPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.SNAP_GUIDE
        strokeWidth = dpf(1.5f)
    }
    private val markerStemPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.withAlpha(FlickyTheme.ACCENT, 0.72f)
        strokeWidth = dpf(1.25f)
    }
    private val markerFlagPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.ACCENT
        style = Paint.Style.FILL
    }
    private val markerFlagStrokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = FlickyTheme.ACCENT_HI
        style = Paint.Style.STROKE
        strokeWidth = dpf(0.9f)
    }
    private val capPath = Path()
    private val markerPath = Path()
    private val itemRect = RectF()

    private val scaleDetector = ScaleGestureDetector(
        context,
        object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
            override fun onScale(detector: ScaleGestureDetector): Boolean {
                val oldScale = pxPerSec
                val next = (pxPerSec * detector.scaleFactor).coerceIn(minPxPerSec, maxPxPerSec)
                if (next != oldScale) {
                    val anchorSec = ((detector.focusX - headerWidth + scrollPx) / oldScale).coerceAtLeast(0f)
                    pxPerSec = next
                    scrollPx = (anchorSec * pxPerSec - (detector.focusX - headerWidth)).coerceAtLeast(0f)
                    clampScroll()
                    invalidate()
                }
                return true
            }
        }
    )

    fun setProject(project: FlickyProject) {
        this.project = project
        clampScroll()
        invalidate()
    }

    fun setPlayheadTicks(ticks: Long, autoFollow: Boolean = false) {
        playheadTicks = ticks.coerceIn(0L, project.durationTicks())
        if (autoFollow && width > headerWidth) {
            val playX = ticksToScreenX(playheadTicks)
            val usable = width - headerWidth
            if (playX > width - dpf(24f)) {
                scrollPx = (ticksToContentX(playheadTicks) - usable * 0.7f).coerceAtLeast(0f)
                clampScroll()
            } else if (playX < headerWidth) {
                scrollPx = (ticksToContentX(playheadTicks) - dpf(24f)).coerceAtLeast(0f)
                clampScroll()
            }
        }
        invalidate()
    }

    fun getPlayheadTicks(): Long = playheadTicks

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val desiredH = (
            rulerHeight +
                laneGap + videoLaneHeight +
                4 * (overlayLaneHeight + laneGap) +
                3 * (titleLaneHeight + laneGap) +
                4 * (audioLaneHeight + laneGap) +
                dpf(8f)
            ).toInt()
        val w = MeasureSpec.getSize(widthMeasureSpec)
        val hMode = MeasureSpec.getMode(heightMeasureSpec)
        val hSize = MeasureSpec.getSize(heightMeasureSpec)
        val h = when (hMode) {
            MeasureSpec.EXACTLY -> hSize
            MeasureSpec.AT_MOST -> desiredH.coerceAtMost(hSize)
            else -> desiredH
        }
        setMeasuredDimension(w, h)
    }

    private fun ticksToContentX(ticks: Long): Float =
        FlickyTime.ticksToSec(ticks).toFloat() * pxPerSec

    private fun ticksToScreenX(ticks: Long): Float =
        headerWidth + ticksToContentX(ticks) - scrollPx

    private fun screenXToTicks(x: Float): Long {
        val contentX = (x - headerWidth + scrollPx).coerceAtLeast(0f)
        val sec = (contentX / pxPerSec).toDouble()
        return FlickyTime.secToTicks(sec).coerceIn(0L, project.durationTicks())
    }

    private fun maxScrollPx(): Float {
        val totalContent = ticksToContentX(project.durationTicks()) + dpf(120f)
        val viewport = (width - headerWidth).coerceAtLeast(1f)
        return (totalContent - viewport).coerceAtLeast(0f)
    }

    private fun clampScroll() {
        scrollPx = scrollPx.coerceIn(0f, maxScrollPx())
    }

    private fun collectSnapEdges(): List<Long> = buildList {
        add(0L)
        add(project.durationTicks())
        project.clips.forEach { add(it.startTicks); add(it.endTicks) }
        project.layers.forEach { add(it.startTicks); add(it.endTicks) }
        project.titles.forEach { add(it.startTicks); add(it.endTicks) }
        project.sounds.forEach { add(it.startTicks); add(it.endTicks) }
        markerTicks.forEach { add(it) }
    }

    private fun applySnap(rawTicks: Long): Long {
        val thresholdPx = dpf(9f)
        var best: Long? = null
        var bestDist = thresholdPx
        val rawX = ticksToScreenX(rawTicks)
        for (edge in collectSnapEdges()) {
            val d = abs(ticksToScreenX(edge) - rawX)
            if (d <= bestDist) {
                bestDist = d
                best = edge
            }
        }
        val wasSnapped = snapTicks != null
        snapTicks = best
        if (wasSnapped != (best != null)) {
            onSnapChanged?.invoke(best != null)
        }
        return best ?: rawTicks
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        scaleDetector.onTouchEvent(event)
        if (scaleDetector.isInProgress) {
            draggingMode = DragMode.NONE
            return true
        }

        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                parent?.requestDisallowInterceptTouchEvent(true)
                downX = event.x
                lastTouchX = event.x
                movedBeyondSlop = false
                draggingMode = if (event.y <= rulerHeight + dpf(10f)) DragMode.SCRUB else DragMode.SCROLL
                if (draggingMode == DragMode.SCRUB) {
                    val snapped = applySnap(screenXToTicks(event.x))
                    playheadTicks = snapped
                    onPlayheadChanged?.invoke(playheadTicks)
                    invalidate()
                }
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val dx = event.x - lastTouchX
                lastTouchX = event.x
                if (abs(event.x - downX) > dpf(5f)) movedBeyondSlop = true
                when (draggingMode) {
                    DragMode.SCRUB -> {
                        val snapped = applySnap(screenXToTicks(event.x))
                        playheadTicks = snapped
                        onPlayheadChanged?.invoke(playheadTicks)
                        invalidate()
                    }
                    DragMode.SCROLL -> {
                        scrollPx -= dx
                        clampScroll()
                        invalidate()
                    }
                    DragMode.NONE -> Unit
                }
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (!movedBeyondSlop && event.x >= headerWidth) {
                    val snapped = applySnap(screenXToTicks(event.x))
                    playheadTicks = snapped
                    onPlayheadChanged?.invoke(playheadTicks)
                }
                snapTicks = null
                onSnapChanged?.invoke(false)
                draggingMode = DragMode.NONE
                parent?.requestDisallowInterceptTouchEvent(false)
                invalidate()
                return true
            }
        }
        return super.onTouchEvent(event)
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat()
        val h = height.toFloat()

        // Base background
        canvas.drawRect(0f, 0f, w, h, bgPaint)

        // Ruler background
        canvas.drawRect(0f, 0f, w, rulerHeight, rulerBgPaint)
        canvas.drawLine(0f, rulerHeight, w, rulerHeight, dividerPaint)

        // Clip scrollable track region
        canvas.save()
        canvas.clipRect(headerWidth, 0f, w, h)

        drawRulerTicks(canvas, w)

        var y = rulerHeight + laneGap
        // V1 Main Video lane
        drawLaneBg(canvas, y, videoLaneHeight, w)
        project.clips.forEach { clip ->
            drawTimelineBlock(
                canvas = canvas,
                startTicks = clip.startTicks,
                endTicks = clip.endTicks,
                top = y + dpf(2f),
                bottom = y + videoLaneHeight - dpf(2f),
                fill = FlickyTheme.LANE_VIDEO,
                stroke = FlickyTheme.LANE_VIDEO_STROKE,
                label = "${clip.label} (${String.format("%.1fs", FlickyTime.ticksToSec(clip.lengthTicks))})",
                waveform = false
            )
        }
        y += videoLaneHeight + laneGap

        // 4 Overlay lanes (O1..O4)
        for (lane in 0 until 4) {
            drawLaneBg(canvas, y, overlayLaneHeight, w)
            project.layers.filter { it.lane == lane }.forEach { layer ->
                drawTimelineBlock(
                    canvas, layer.startTicks, layer.endTicks,
                    y + dpf(1.5f), y + overlayLaneHeight - dpf(1.5f),
                    FlickyTheme.LANE_OVERLAY, FlickyTheme.LANE_OVERLAY_STROKE,
                    layer.label, waveform = false
                )
            }
            y += overlayLaneHeight + laneGap
        }

        // 3 Title lanes (T1..T3)
        for (lane in 0 until 3) {
            drawLaneBg(canvas, y, titleLaneHeight, w)
            project.titles.filter { it.lane == lane }.forEach { title ->
                drawTimelineBlock(
                    canvas, title.startTicks, title.endTicks,
                    y + dpf(1.5f), y + titleLaneHeight - dpf(1.5f),
                    FlickyTheme.LANE_TITLE, FlickyTheme.LANE_TITLE_STROKE,
                    "T: ${title.text}", waveform = false
                )
            }
            y += titleLaneHeight + laneGap
        }

        // 4 Audio lanes (A1..A4)
        for (lane in 0 until 4) {
            drawLaneBg(canvas, y, audioLaneHeight, w)
            project.sounds.filter { it.lane == lane }.forEach { sound ->
                drawTimelineBlock(
                    canvas, sound.startTicks, sound.endTicks,
                    y + dpf(1.5f), y + audioLaneHeight - dpf(1.5f),
                    FlickyTheme.LANE_AUDIO, FlickyTheme.LANE_AUDIO_STROKE,
                    sound.label, waveform = true
                )
            }
            y += audioLaneHeight + laneGap
        }

        // Visual snap guide line
        snapTicks?.let { st ->
            val sx = ticksToScreenX(st)
            if (sx in headerWidth..w) {
                canvas.drawLine(sx, rulerHeight, sx, h, snapPaint)
            }
        }

        // User marker pin flags on ruler
        drawMarkers(canvas, w, h)

        // Playhead line + handle
        val px = ticksToScreenX(playheadTicks)
        if (px >= headerWidth - dpf(8f) && px <= w + dpf(8f)) {
            canvas.drawLine(px, rulerHeight - dpf(2f), px, h, playheadPaint)
            capPath.reset()
            val cw = dpf(6f)
            val ch = dpf(11f)
            capPath.moveTo(px - cw, dpf(4f))
            capPath.lineTo(px + cw, dpf(4f))
            capPath.lineTo(px + cw, ch)
            capPath.lineTo(px, ch + dpf(6f))
            capPath.lineTo(px - cw, ch)
            capPath.close()
            canvas.drawPath(capPath, playheadCapPaint)
            canvas.drawPath(capPath, playheadCapStrokePaint)
        }

        canvas.restore()

        // Track headers column (pinned left)
        canvas.drawRect(0f, 0f, headerWidth, h, headerBgPaint)
        canvas.drawLine(headerWidth, 0f, headerWidth, h, dividerPaint)
        canvas.drawLine(0f, rulerHeight, headerWidth, rulerHeight, dividerPaint)

        var hy = rulerHeight + laneGap
        drawHeaderLabel(canvas, "V1", hy, videoLaneHeight, FlickyTheme.TRACK_VIDEO)
        hy += videoLaneHeight + laneGap
        for (lane in 0 until 4) {
            drawHeaderLabel(canvas, "O${lane + 1}", hy, overlayLaneHeight, FlickyTheme.TRACK_LAYER)
            hy += overlayLaneHeight + laneGap
        }
        for (lane in 0 until 3) {
            drawHeaderLabel(canvas, "T${lane + 1}", hy, titleLaneHeight, FlickyTheme.TRACK_TITLE)
            hy += titleLaneHeight + laneGap
        }
        for (lane in 0 until 4) {
            drawHeaderLabel(canvas, "A${lane + 1}", hy, audioLaneHeight, FlickyTheme.TRACK_AUDIO)
            hy += audioLaneHeight + laneGap
        }
    }

    private fun drawRulerTicks(canvas: Canvas, viewW: Float) {
        val majorStepSec = when {
            pxPerSec >= dpf(110f) -> 1
            pxPerSec >= dpf(55f) -> 2
            else -> 5
        }
        val subStepsPerSec = when {
            pxPerSec >= dpf(200f) -> 10 // 0.1s ticks
            pxPerSec >= dpf(145f) -> 5  // 0.2s ticks
            pxPerSec >= dpf(95f) -> 2   // 0.5s ticks
            else -> 1                   // whole seconds only
        }
        val startSec = floor((scrollPx / pxPerSec).toDouble()).toInt().coerceAtLeast(0)
        val endSec = ceil(((scrollPx + viewW - headerWidth) / pxPerSec).toDouble()).toInt() + 2
        val startStep = startSec * subStepsPerSec
        val endStep = endSec * subStepsPerSec
        val showHalfLabels = pxPerSec >= dpf(210f) && subStepsPerSec == 10

        for (step in startStep..endStep) {
            val sec = step / subStepsPerSec
            val sub = step % subStepsPerSec
            val timeSec = step.toFloat() / subStepsPerSec
            val x = headerWidth + timeSec * pxPerSec - scrollPx
            if (x < headerWidth - dpf(24f) || x > viewW + dpf(24f)) continue

            when {
                sub == 0 && sec % majorStepSec == 0 -> {
                    canvas.drawLine(x, rulerHeight - dpf(11f), x, rulerHeight, tickPaint)
                    val mm = sec / 60
                    val ss = sec % 60
                    canvas.drawText(String.format("%02d:%02d", mm, ss), x + dpf(3f), dpf(12f), rulerTextPaint)
                }
                sub == 0 -> {
                    canvas.drawLine(x, rulerHeight - dpf(6f), x, rulerHeight, minorTickPaint)
                }
                subStepsPerSec == 10 && sub == 5 -> {
                    canvas.drawLine(x, rulerHeight - dpf(6f), x, rulerHeight, minorTickPaint)
                    if (showHalfLabels) {
                        val mm = sec / 60
                        val ss = sec % 60
                        canvas.drawText(String.format("%02d:%02d.5", mm, ss), x + dpf(2.5f), dpf(12f), rulerTextPaint)
                    }
                }
                else -> {
                    canvas.drawLine(x, rulerHeight - dpf(3.5f), x, rulerHeight, subTickPaint)
                }
            }
        }
    }

    private fun drawMarkers(canvas: Canvas, viewW: Float, viewH: Float) {
        if (markerTicks.isEmpty()) return
        val flagTop = rulerHeight - dpf(14f)
        val flagMid = rulerHeight - dpf(9.5f)
        val flagBot = rulerHeight - dpf(5f)
        val flagW = dpf(8f)

        for (tick in markerTicks) {
            val mx = ticksToScreenX(tick)
            if (mx < headerWidth - flagW || mx > viewW + flagW) continue

            // Pin stem from ruler into track area
            canvas.drawLine(mx, flagTop, mx, viewH, markerStemPaint)

            // Crisp Signal Vermilion flag pennant
            markerPath.reset()
            markerPath.moveTo(mx, flagTop)
            markerPath.lineTo(mx + flagW, flagMid)
            markerPath.lineTo(mx, flagBot)
            markerPath.close()
            canvas.drawPath(markerPath, markerFlagPaint)
            canvas.drawPath(markerPath, markerFlagStrokePaint)
        }
    }

    private fun drawLaneBg(canvas: Canvas, top: Float, height: Float, viewW: Float) {
        canvas.drawRect(headerWidth, top, viewW, top + height, laneBgPaint)
    }

    private fun drawHeaderLabel(canvas: Canvas, label: String, top: Float, height: Float, color: Int) {
        headerBarPaint.color = color
        canvas.drawRect(0f, top + dpf(1f), dpf(3f), top + height - dpf(1f), headerBarPaint)
        laneLabelPaint.color = color
        val baseline = top + height * 0.5f - (laneLabelPaint.descent() + laneLabelPaint.ascent()) * 0.5f
        canvas.drawText(label, headerWidth * 0.5f + dpf(1f), baseline, laneLabelPaint)
    }

    private fun drawTimelineBlock(
        canvas: Canvas,
        startTicks: Long,
        endTicks: Long,
        top: Float,
        bottom: Float,
        fill: Int,
        stroke: Int,
        label: String,
        waveform: Boolean
    ) {
        val left = ticksToScreenX(startTicks)
        val right = ticksToScreenX(endTicks)
        if (right < headerWidth || left > width) return

        itemRect.set(left, top, right.coerceAtLeast(left + dpf(8f)), bottom)
        val r = dpf(4f)
        itemFillPaint.color = fill
        canvas.drawRoundRect(itemRect, r, r, itemFillPaint)

        if (waveform && itemRect.width() > dpf(16f)) {
            val midY = (top + bottom) * 0.5f
            val maxAmp = (bottom - top) * 0.34f
            val step = dpf(4f)
            var wx = itemRect.left + dpf(4f)
            var i = 0
            while (wx < itemRect.right - dpf(4f)) {
                val amp = (abs(sin(i * 0.72 + startTicks * 0.000001)) * 0.7 + 0.25).toFloat() * maxAmp
                canvas.drawLine(wx, midY - amp, wx, midY + amp, waveformPaint)
                wx += step
                i++
            }
        }

        itemStrokePaint.color = stroke
        canvas.drawRoundRect(itemRect, r, r, itemStrokePaint)

        if (itemRect.width() > dpf(28f)) {
            canvas.save()
            canvas.clipRect(itemRect.left + dpf(4f), top, itemRect.right - dpf(4f), bottom)
            val baseline = (top + bottom) * 0.5f - (itemTextPaint.descent() + itemTextPaint.ascent()) * 0.5f
            canvas.drawText(label, itemRect.left + dpf(6f), baseline, itemTextPaint)
            canvas.restore()
        }
    }
}
