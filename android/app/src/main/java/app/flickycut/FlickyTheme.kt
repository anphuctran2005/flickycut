package app.flickycut

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.animation.DecelerateInterpolator
import android.widget.LinearLayout
import android.widget.TextView

/**
 * FlickyCut Obsidian Studio + Signal Vermilion design system.
 * Exact shared palette matching Windows desktop:
 * BACK #090B0E, SURFACE_LO #0E1116, PANEL #13171F, CARD #191F29, RAISED #222A38,
 * HOVER #2C3648, BORDER #283140, BORDER_HI #3D4B63, TEXT #F4F6FA,
 * TEXT_SUB #B8C2D4, DIM #7D8A9F, ACCENT #FF5A36, ACCENT_HI #FF7A59,
 * ACCENT_SOFT rgba(255,90,54,0.18), WARN #FF3B5C.
 */
object FlickyTheme {
    const val BACK: Int = 0xFF090B0E.toInt()
    const val SURFACE_LO: Int = 0xFF0E1116.toInt()
    const val PANEL: Int = 0xFF13171F.toInt()
    const val CARD: Int = 0xFF191F29.toInt()
    const val RAISED: Int = 0xFF222A38.toInt()
    const val HOVER: Int = 0xFF2C3648.toInt()
    const val BORDER: Int = 0xFF283140.toInt()
    const val BORDER_HI: Int = 0xFF3D4B63.toInt()
    const val TEXT: Int = 0xFFF4F6FA.toInt()
    const val TEXT_SUB: Int = 0xFFB8C2D4.toInt()
    const val DIM: Int = 0xFF7D8A9F.toInt()
    const val ACCENT: Int = 0xFFFF5A36.toInt()
    const val ACCENT_HI: Int = 0xFFFF7A59.toInt()
    const val ACCENT_SOFT: Int = 0x2EFF5A36
    const val WARN: Int = 0xFFFF3B5C.toInt()

    // Semantic track colors
    const val TRACK_VIDEO: Int = 0xFF38BDF8.toInt() // Filmstrip Cyan
    const val TRACK_LAYER: Int = 0xFFA78BFA.toInt() // Prism Violet
    const val TRACK_TITLE: Int = 0xFFFBBF24.toInt() // Cue Amber
    const val TRACK_AUDIO: Int = 0xFF2DD4BF.toInt() // Wave Teal

    // Track lane colors for the custom Canvas timeline
    const val LANE_VIDEO: Int = 0xFF12283A.toInt()
    const val LANE_VIDEO_STROKE: Int = TRACK_VIDEO
    const val LANE_OVERLAY: Int = 0xFF211A38.toInt()
    const val LANE_OVERLAY_STROKE: Int = TRACK_LAYER
    const val LANE_TITLE: Int = 0xFF31240F.toInt()
    const val LANE_TITLE_STROKE: Int = TRACK_TITLE
    const val LANE_AUDIO: Int = 0xFF102A28.toInt()
    const val LANE_AUDIO_STROKE: Int = TRACK_AUDIO
    const val SNAP_GUIDE: Int = ACCENT_HI

    const val RADIUS_SM = 6f
    const val RADIUS_MD = 10f
    const val RADIUS_LG = 14f
    const val RADIUS_PILL = 999f

    private val pressInterpolator = DecelerateInterpolator()

    fun withAlpha(color: Int, alpha: Float): Int {
        val a = (alpha.coerceIn(0f, 1f) * 255f).toInt()
        return Color.argb(a, Color.red(color), Color.green(color), Color.blue(color))
    }

    fun rounded(
        context: Context,
        fill: Int,
        radiusDp: Float = RADIUS_MD,
        strokeColor: Int = Color.TRANSPARENT,
        strokeDp: Float = 0f
    ): GradientDrawable = GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        setColor(fill)
        cornerRadius = context.dpf(radiusDp)
        if (strokeDp > 0f) {
            setStroke(context.dp(strokeDp), strokeColor)
        }
    }

    /**
     * Subtle hardware-inspired top hairline specular border layered over a rounded surface.
     */
    fun specularCard(
        context: Context,
        fill: Int,
        radiusDp: Float = RADIUS_MD,
        strokeColor: Int = BORDER,
        strokeDp: Float = 1f,
        highlightColor: Int = withAlpha(TEXT, 0.14f)
    ): android.graphics.drawable.LayerDrawable {
        val base = rounded(context, fill, radiusDp, strokeColor, strokeDp)
        val topLine = GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            setColor(highlightColor)
            cornerRadius = context.dpf(radiusDp)
        }
        val layers = android.graphics.drawable.LayerDrawable(arrayOf(base, topLine))
        val insetH = context.dp(radiusDp * 0.6f).coerceAtLeast(context.dp(4))
        layers.setLayerInset(1, insetH, context.dp(1), insetH, context.dp(1))
        layers.setLayerGravity(1, Gravity.TOP or Gravity.FILL_HORIZONTAL)
        layers.setLayerHeight(1, context.dp(1).coerceAtLeast(1))
        return layers
    }

    fun ripple(
        context: Context,
        fill: Int,
        radiusDp: Float = RADIUS_MD,
        strokeColor: Int = Color.TRANSPARENT,
        strokeDp: Float = 0f,
        rippleColor: Int = withAlpha(ACCENT_HI, 0.22f)
    ): RippleDrawable {
        val content = rounded(context, fill, radiusDp, strokeColor, strokeDp)
        val mask = rounded(context, Color.WHITE, radiusDp)
        return RippleDrawable(ColorStateList.valueOf(rippleColor), content, mask)
    }

    fun rippleSpecular(
        context: Context,
        fill: Int,
        radiusDp: Float = RADIUS_MD,
        strokeColor: Int = BORDER,
        strokeDp: Float = 1f,
        highlightColor: Int = withAlpha(TEXT, 0.14f),
        rippleColor: Int = withAlpha(ACCENT_HI, 0.22f)
    ): RippleDrawable {
        val content = specularCard(context, fill, radiusDp, strokeColor, strokeDp, highlightColor)
        val mask = rounded(context, Color.WHITE, radiusDp)
        return RippleDrawable(ColorStateList.valueOf(rippleColor), content, mask)
    }

    /**
     * Smooth press-scale micro-interaction that returns false so click listeners continue to fire.
     */
    fun attachPressScale(view: View, scale: Float = 0.96f) {
        view.setOnTouchListener { v, event ->
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    v.animate()
                        .scaleX(scale)
                        .scaleY(scale)
                        .setDuration(90L)
                        .setInterpolator(pressInterpolator)
                        .start()
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    v.animate()
                        .scaleX(1f)
                        .scaleY(1f)
                        .setDuration(120L)
                        .setInterpolator(pressInterpolator)
                        .start()
                }
            }
            false
        }
    }

    /**
     * Compact rounded contextual tip/onboarding card matching the dark studio palette.
     */
    fun tipCard(ctx: Context, text: String, accent: Boolean = false): View {
        val fill = if (accent) ACCENT_SOFT else CARD
        val stroke = if (accent) withAlpha(ACCENT, 0.45f) else BORDER
        val row = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = rounded(ctx, fill, RADIUS_MD, stroke, 1f)
            setPadding(ctx.dp(12), ctx.dp(9), ctx.dp(12), ctx.dp(9))
        }
        val dot = TextView(ctx).apply {
            this.text = if (accent) "◆" else "i"
            setTextColor(if (accent) ACCENT_HI else DIM)
            textSize = 11.5f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            gravity = Gravity.CENTER
            background = rounded(
                ctx,
                if (accent) withAlpha(ACCENT, 0.18f) else RAISED,
                RADIUS_PILL
            )
            layoutParams = LinearLayout.LayoutParams(ctx.dp(20), ctx.dp(20)).apply {
                marginEnd = ctx.dp(9)
            }
        }
        val body = TextView(ctx).apply {
            this.text = text
            setTextColor(if (accent) TEXT else DIM)
            textSize = 11.5f
            setLineSpacing(ctx.dpf(1.5f), 1f)
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        row.addView(dot)
        row.addView(body)
        return row
    }
}

fun Context.dp(value: Float): Int = TypedValue.applyDimension(
    TypedValue.COMPLEX_UNIT_DIP,
    value,
    resources.displayMetrics
).toInt()

fun Context.dp(value: Int): Int = dp(value.toFloat())

fun Context.dpf(value: Float): Float = TypedValue.applyDimension(
    TypedValue.COMPLEX_UNIT_DIP,
    value,
    resources.displayMetrics
)

fun View.dp(value: Float): Int = context.dp(value)
fun View.dp(value: Int): Int = context.dp(value.toFloat())
fun View.dpf(value: Float): Float = context.dpf(value)
