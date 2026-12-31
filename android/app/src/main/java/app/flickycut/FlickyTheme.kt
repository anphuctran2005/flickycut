package app.flickycut

import android.content.Context
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.content.res.ColorStateList
import android.util.TypedValue
import android.view.View

/**
 * FlickyCut warm dark studio design system.
 * Palette mirrors app/canvas.rs:
 * BACK #101214, PANEL #1A1C1F, CARD #212428, RAISED #2D3034,
 * HOVER #3F4349, BORDER #363A3F, ACCENT #E0B43A, ACCENT_HI #EDC65A,
 * TEXT #F0F2F4, DIM #969CA4, WARN #F06B5A.
 */
object FlickyTheme {
    const val BACK: Int = 0xFF101214.toInt()
    const val PANEL: Int = 0xFF1A1C1F.toInt()
    const val CARD: Int = 0xFF212428.toInt()
    const val RAISED: Int = 0xFF2D3034.toInt()
    const val HOVER: Int = 0xFF3F4349.toInt()
    const val BORDER: Int = 0xFF363A3F.toInt()
    const val ACCENT: Int = 0xFFE0B43A.toInt()
    const val ACCENT_HI: Int = 0xFFEDC65A.toInt()
    const val TEXT: Int = 0xFFF0F2F4.toInt()
    const val DIM: Int = 0xFF969CA4.toInt()
    const val WARN: Int = 0xFFF06B5A.toInt()

    // Track lane colors for the custom Canvas timeline
    const val LANE_VIDEO: Int = 0xFF2D4356.toInt()
    const val LANE_VIDEO_STROKE: Int = 0xFF4F7DA3.toInt()
    const val LANE_OVERLAY: Int = 0xFF334139.toInt()
    const val LANE_OVERLAY_STROKE: Int = 0xFF5C856F.toInt()
    const val LANE_TITLE: Int = 0xFF45354B.toInt()
    const val LANE_TITLE_STROKE: Int = 0xFF8C6399.toInt()
    const val LANE_AUDIO: Int = 0xFF263B3D.toInt()
    const val LANE_AUDIO_STROKE: Int = 0xFF3C8A8E.toInt()
    const val SNAP_GUIDE: Int = 0xFFEDC65A.toInt()

    const val RADIUS_SM = 6f
    const val RADIUS_MD = 10f
    const val RADIUS_LG = 14f
    const val RADIUS_PILL = 999f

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
