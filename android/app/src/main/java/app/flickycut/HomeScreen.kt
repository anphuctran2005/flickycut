package app.flickycut

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * FlickyCut Home Hub:
 * - Brand header + VI/EN language toggle
 * - 6-card grid: 16:9, 9:16, 1:1, 4:5, Import media, Open project (.flicky)
 * - Persisted Recent Projects list
 */
class HomeScreen(
    context: Context,
    private val recentStore: RecentProjectsStore,
    private val onToggleLanguage: () -> Unit,
    private val onNewProject: (Aspect) -> Unit,
    private val onImportMedia: () -> Unit,
    private val onOpenProject: () -> Unit,
    private val onOpenRecent: (RecentProjectEntry) -> Unit
) : ScrollView(context) {

    init {
        setBackgroundColor(FlickyTheme.BACK)
        isFillViewport = true
        buildUi()
    }

    private fun buildUi() {
        removeAllViews()

        val root = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(18), dp(20), dp(18), dp(28))
        }

        // Top Header
        val header = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { bottomMargin = dp(20) }
        }

        val logo = ImageView(context).apply {
            setImageResource(R.drawable.ic_launcher_foreground)
            background = FlickyTheme.specularCard(context, FlickyTheme.CARD, 10f, FlickyTheme.BORDER_HI, 1f)
            setPadding(dp(2), dp(2), dp(2), dp(2))
            layoutParams = LinearLayout.LayoutParams(dp(42), dp(42)).apply {
                marginEnd = dp(12)
            }
        }

        val titleCol = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        val brand = TextView(context).apply {
            text = "FlickyCut"
            setTextColor(FlickyTheme.TEXT)
            textSize = 22f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        val subtitle = TextView(context).apply {
            val coreMode = if (NativeBridge.current.isNativeLoaded) "NDK Core" else "Kotlin Preview"
            text = Strings.tr("Trình dựng video studio · $coreMode", "Studio video editor · $coreMode")
            setTextColor(FlickyTheme.TEXT_SUB)
            textSize = 12f
        }
        titleCol.addView(brand)
        titleCol.addView(subtitle)

        val langBtn = TextView(context).apply {
            text = Strings.langBadge
            setTextColor(FlickyTheme.ACCENT_HI)
            textSize = 12.5f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            gravity = Gravity.CENTER
            background = FlickyTheme.rippleSpecular(
                context, FlickyTheme.CARD, FlickyTheme.RADIUS_PILL, FlickyTheme.BORDER_HI, 1f
            )
            setPadding(dp(14), dp(8), dp(14), dp(8))
            setOnClickListener { onToggleLanguage() }
            FlickyTheme.attachPressScale(this, 0.94f)
        }

        header.addView(logo)
        header.addView(titleCol)
        header.addView(langBtn)
        root.addView(header)

        // Section: New Project
        val sectionNew = TextView(context).apply {
            text = Strings.tr("Dự án mới", "New Project")
            setTextColor(FlickyTheme.DIM)
            textSize = 12.5f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { bottomMargin = dp(10) }
        }
        root.addView(sectionNew)

        // 6-card grid (3 rows x 2 columns)
        val row1 = gridRow()
        row1.addView(aspectCard(Aspect.WIDE), cellParams(endMargin = true))
        row1.addView(aspectCard(Aspect.TALL), cellParams(endMargin = false))
        root.addView(row1)

        val row2 = gridRow()
        row2.addView(aspectCard(Aspect.SQUARE), cellParams(endMargin = true))
        row2.addView(aspectCard(Aspect.PORTRAIT), cellParams(endMargin = false))
        root.addView(row2)

        val row3 = gridRow()
        row3.addView(
            actionCard(
                badge = "＋",
                title = Strings.tr("Nhập media", "Import media"),
                subtitle = Strings.tr("Video, ảnh & âm thanh", "Video, photo & audio"),
                accent = true,
                onClick = onImportMedia
            ),
            cellParams(endMargin = true)
        )
        row3.addView(
            actionCard(
                badge = "📂",
                title = Strings.tr("Mở dự án", "Open project"),
                subtitle = Strings.tr("Chọn tệp .flicky", "Pick a .flicky file"),
                accent = false,
                onClick = onOpenProject
            ),
            cellParams(endMargin = false)
        )
        root.addView(row3)

        // Contextual tip card beneath the 6-card grid
        val tip = FlickyTheme.tipCard(
            context,
            Strings.tr(
                "Tương thích tệp .flicky với FlickyCut Windows. Chạm một tỷ lệ khung hình bên trên để tạo nhanh.",
                "Seamless .flicky project compatibility with FlickyCut Windows. Tap an aspect ratio above to start fast."
            ),
            accent = true
        ).apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(4) }
        }
        root.addView(tip)

        // Recent Projects
        val sectionRecent = TextView(context).apply {
            text = Strings.tr("Dự án gần đây", "Recent Projects")
            setTextColor(FlickyTheme.DIM)
            textSize = 12.5f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply {
                topMargin = dp(18)
                bottomMargin = dp(10)
            }
        }
        root.addView(sectionRecent)

        val recents = recentStore.list()
        if (recents.isEmpty()) {
            val emptyCard = TextView(context).apply {
                text = Strings.tr(
                    "Chưa có dự án nào. Chạm một tỷ lệ khung hình bên trên để bắt đầu.",
                    "No recent projects yet. Tap an aspect ratio card above to start editing."
                )
                setTextColor(FlickyTheme.DIM)
                textSize = 13f
                gravity = Gravity.CENTER
                background = FlickyTheme.rounded(context, FlickyTheme.PANEL, FlickyTheme.RADIUS_MD, FlickyTheme.BORDER, 1f)
                setPadding(dp(16), dp(22), dp(16), dp(22))
            }
            root.addView(emptyCard)
        } else {
            val fmt = SimpleDateFormat("dd MMM · HH:mm", Locale.getDefault())
            recents.forEach { entry ->
                val row = LinearLayout(context).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                    background = FlickyTheme.ripple(
                        context, FlickyTheme.CARD, FlickyTheme.RADIUS_MD, FlickyTheme.BORDER, 1f
                    )
                    setPadding(dp(14), dp(12), dp(14), dp(12))
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT
                    ).apply { bottomMargin = dp(8) }
                    setOnClickListener { onOpenRecent(entry) }
                    FlickyTheme.attachPressScale(this)
                }

                val aspectColor = aspectColor(entry.aspect)
                val pill = TextView(context).apply {
                    text = entry.aspect.id
                    setTextColor(aspectColor)
                    textSize = 11.5f
                    typeface = Typeface.MONOSPACE
                    background = FlickyTheme.rounded(
                        context,
                        FlickyTheme.withAlpha(aspectColor, 0.14f),
                        FlickyTheme.RADIUS_SM,
                        FlickyTheme.withAlpha(aspectColor, 0.45f),
                        1f
                    )
                    setPadding(dp(8), dp(6), dp(8), dp(6))
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.WRAP_CONTENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT
                    ).apply { marginEnd = dp(12) }
                }

                val info = LinearLayout(context).apply {
                    orientation = LinearLayout.VERTICAL
                    layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                }
                val nameTv = TextView(context).apply {
                    text = entry.name
                    setTextColor(FlickyTheme.TEXT)
                    textSize = 14f
                    typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
                }
                val metaTv = TextView(context).apply {
                    val dur = FlickyTime.formatTimecode(entry.durationTicks)
                    val stamp = if (entry.updatedAtMs > 0) fmt.format(Date(entry.updatedAtMs)) else ""
                    text = "$dur · $stamp"
                    setTextColor(FlickyTheme.TEXT_SUB)
                    textSize = 11.5f
                }
                info.addView(nameTv)
                info.addView(metaTv)

                val chevron = TextView(context).apply {
                    text = "›"
                    setTextColor(FlickyTheme.DIM)
                    textSize = 20f
                }

                row.addView(pill)
                row.addView(info)
                row.addView(chevron)
                root.addView(row)
            }
        }

        addView(root)
    }

    private fun aspectColor(aspect: Aspect): Int = when (aspect) {
        Aspect.WIDE -> FlickyTheme.TRACK_VIDEO   // Filmstrip Cyan #38BDF8
        Aspect.TALL -> FlickyTheme.ACCENT        // Signal Vermilion #FF5A36
        Aspect.SQUARE -> FlickyTheme.TRACK_LAYER // Prism Violet #A78BFA
        Aspect.PORTRAIT -> FlickyTheme.TRACK_TITLE // Cue Amber #FBBF24
    }

    private fun gridRow(): LinearLayout = LinearLayout(context).apply {
        orientation = LinearLayout.HORIZONTAL
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.WRAP_CONTENT
        ).apply { bottomMargin = dp(10) }
    }

    private fun cellParams(endMargin: Boolean): LinearLayout.LayoutParams =
        LinearLayout.LayoutParams(0, dp(102), 1f).apply {
            if (endMargin) marginEnd = dp(10)
        }

    private fun aspectCard(aspect: Aspect): View {
        val accent = aspectColor(aspect)
        val card = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_VERTICAL
            background = FlickyTheme.rippleSpecular(
                context = context,
                fill = FlickyTheme.CARD,
                radiusDp = FlickyTheme.RADIUS_MD,
                strokeColor = FlickyTheme.withAlpha(accent, 0.36f),
                strokeDp = 1f,
                highlightColor = FlickyTheme.withAlpha(accent, 0.45f),
                rippleColor = FlickyTheme.withAlpha(accent, 0.22f)
            )
            setPadding(dp(14), dp(12), dp(14), dp(12))
            setOnClickListener { onNewProject(aspect) }
            FlickyTheme.attachPressScale(this)
        }

        val top = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { bottomMargin = dp(10) }
        }

        val frameIcon = AspectPreviewIcon(context, aspect, accent).apply {
            layoutParams = LinearLayout.LayoutParams(dp(34), dp(28)).apply {
                marginEnd = dp(10)
            }
        }

        val idText = TextView(context).apply {
            text = aspect.id
            setTextColor(accent)
            textSize = 17f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            background = FlickyTheme.rounded(
                context,
                FlickyTheme.withAlpha(accent, 0.12f),
                FlickyTheme.RADIUS_SM,
                FlickyTheme.withAlpha(accent, 0.30f),
                0.8f
            )
            setPadding(dp(7), dp(2), dp(7), dp(2))
        }

        top.addView(frameIcon)
        top.addView(idText)

        val subText = TextView(context).apply {
            text = aspect.label()
            setTextColor(FlickyTheme.TEXT_SUB)
            textSize = 12f
        }

        card.addView(top)
        card.addView(subText)
        return card
    }

    private fun actionCard(
        badge: String,
        title: String,
        subtitle: String,
        accent: Boolean,
        onClick: () -> Unit
    ): View {
        val bg = if (accent) FlickyTheme.ACCENT_SOFT else FlickyTheme.PANEL
        val stroke = if (accent) FlickyTheme.ACCENT else FlickyTheme.BORDER_HI
        val highlight = if (accent) FlickyTheme.withAlpha(FlickyTheme.ACCENT_HI, 0.55f) else FlickyTheme.withAlpha(FlickyTheme.TEXT, 0.12f)
        val card = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_VERTICAL
            background = FlickyTheme.rippleSpecular(
                context = context,
                fill = bg,
                radiusDp = FlickyTheme.RADIUS_MD,
                strokeColor = stroke,
                strokeDp = 1f,
                highlightColor = highlight
            )
            setPadding(dp(14), dp(12), dp(14), dp(12))
            setOnClickListener { onClick() }
            FlickyTheme.attachPressScale(this)
        }

        val badgeTv = TextView(context).apply {
            text = badge
            setTextColor(if (accent) FlickyTheme.ACCENT_HI else FlickyTheme.TEXT)
            textSize = 18f
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { bottomMargin = dp(4) }
        }

        val titleTv = TextView(context).apply {
            text = title
            setTextColor(FlickyTheme.TEXT)
            textSize = 14.5f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }

        val subTv = TextView(context).apply {
            text = subtitle
            setTextColor(FlickyTheme.TEXT_SUB)
            textSize = 11.5f
        }

        card.addView(badgeTv)
        card.addView(titleTv)
        card.addView(subTv)
        return card
    }

    private class AspectPreviewIcon(
        context: Context,
        private val aspect: Aspect,
        accentColor: Int
    ) : View(context) {
        private val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = accentColor
            style = Paint.Style.STROKE
            strokeWidth = dpf(1.8f)
        }
        private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = FlickyTheme.withAlpha(accentColor, 0.18f)
            style = Paint.Style.FILL
        }
        private val rect = RectF()

        override fun onDraw(canvas: Canvas) {
            super.onDraw(canvas)
            val pad = dpf(2f)
            val maxW = width - pad * 2f
            val maxH = height - pad * 2f
            val ratio = aspect.ratioW / aspect.ratioH
            var rw = maxW
            var rh = rw / ratio
            if (rh > maxH) {
                rh = maxH
                rw = rh * ratio
            }
            val left = (width - rw) * 0.5f
            val top = (height - rh) * 0.5f
            rect.set(left, top, left + rw, top + rh)
            canvas.drawRoundRect(rect, dpf(3f), dpf(3f), fillPaint)
            canvas.drawRoundRect(rect, dpf(3f), dpf(3f), strokePaint)
        }
    }
}
