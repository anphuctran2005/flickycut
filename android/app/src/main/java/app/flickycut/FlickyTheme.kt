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
    const val BORDER_HI: Int = 0xFF4C5158.toInt()
    const val ACCENT: Int = 0xFFE0B43A.toInt()
    const val ACCENT_HI: Int = 0xFFEDC65A.toInt()
    const val ACCENT_SOFT: Int = 0x24E0B43A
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
