package app.flickycut

import android.app.Dialog
import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.Window
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.Switch
import android.widget.TextView

/**
 * Phase 9 Export Pro dialog:
 * - Resolution: 720p / 1080p / 4K
 * - FPS: 24 / 25 / 30 / 50 / 60
 * - Codec: H.264 / HEVC
 * - Bitrate slider (Mbps)
 * - Audio-only toggle (M4A / WAV / MP3)
 * - Live estimated file size readout
 */
class ExportDialog(
    private val context: Context,
    private val project: FlickyProject,
    private val onExportConfirmed: (ExportPreset) -> Unit
) {
    private val preset = project.exportPreset.copy()

    fun show() {
        val dialog = Dialog(context)
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE)
        dialog.window?.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))

        val card = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            background = FlickyTheme.specularCard(context, FlickyTheme.PANEL, FlickyTheme.RADIUS_LG, FlickyTheme.BORDER_HI, 1f)
            setPadding(dp(18), dp(16), dp(18), dp(16))
        }

        // Header
        val header = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        val title = TextView(context).apply {
            text = Strings.tr("Xuất video Pro", "Export Pro")
            setTextColor(FlickyTheme.TEXT)
            textSize = 18f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        val closeBtn = TextView(context).apply {
            text = "✕"
            setTextColor(FlickyTheme.DIM)
            textSize = 18f
            setPadding(dp(8), dp(4), dp(4), dp(4))
            setOnClickListener { dialog.dismiss() }
        }
        header.addView(title)
        header.addView(closeBtn)
        card.addView(header)

        val sizeBadge = TextView(context).apply {
            setTextColor(FlickyTheme.ACCENT_HI)
            textSize = 13f
            typeface = Typeface.MONOSPACE
            background = FlickyTheme.rounded(
                context,
                FlickyTheme.SURFACE_LO,
                FlickyTheme.RADIUS_SM,
                FlickyTheme.withAlpha(FlickyTheme.ACCENT, 0.45f),
                1f
            )
            setPadding(dp(12), dp(8), dp(12), dp(8))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply {
                topMargin = dp(10)
                bottomMargin = dp(12)
            }
        }

        fun updateSummary() {
            val dur = project.durationTicks()
            val est = preset.estimateSizeLabel(dur)
            val detail = if (preset.audioOnly) {
                "${preset.audioFormat.id} · ${preset.audioFormat.kbps} kbps"
            } else {
                val (w, h) = project.aspect.size(preset.resolution)
                "${w}×${h} · ${preset.fps}fps · ${preset.codec.id} · ${preset.bitrateMbps} Mbps"
            }
            sizeBadge.text = Strings.tr("Ước tính: $est  ($detail)", "Est. size: $est  ($detail)")
        }

        card.addView(sizeBadge)

        val videoControls = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
        }

        // Resolution
        videoControls.addView(sectionLabel(Strings.tr("Độ phân giải", "Resolution")))
        val bitrateLabel = TextView(context).apply {
            setTextColor(FlickyTheme.TEXT)
            textSize = 13f
            typeface = Typeface.MONOSPACE
        }
        val bitrateSeek = SeekBar(context).apply {
            max = 56 // 4..60 Mbps
            progress = (preset.bitrateMbps - 4).coerceIn(0, 56)
            val accentTint = android.content.res.ColorStateList.valueOf(FlickyTheme.ACCENT)
            val trackTint = android.content.res.ColorStateList.valueOf(FlickyTheme.BORDER_HI)
            progressTintList = accentTint
            thumbTintList = accentTint
            progressBackgroundTintList = trackTint
        }

        videoControls.addView(
            chipRow(
                items = ExportResolution.values().map { it.id },
                selectedIndex = ExportResolution.values().indexOf(preset.resolution)
            ) { idx ->
                val res = ExportResolution.values()[idx]
                preset.resolution = res
                preset.bitrateMbps = res.defaultMbps
                bitrateSeek.progress = (preset.bitrateMbps - 4).coerceIn(0, 56)
                bitrateLabel.text = "${preset.bitrateMbps} Mbps"
                updateSummary()
            }
        )

        // FPS
        videoControls.addView(sectionLabel(Strings.tr("Tốc độ khung hình (FPS)", "Frame Rate (FPS)")))
        videoControls.addView(
            chipRow(
                items = ExportPreset.FPS_OPTIONS.map { "${it}" },
                selectedIndex = ExportPreset.FPS_OPTIONS.indexOf(preset.fps).coerceAtLeast(2)
            ) { idx ->
                preset.fps = ExportPreset.FPS_OPTIONS[idx]
                updateSummary()
            }
        )

        // Codec
        videoControls.addView(sectionLabel(Strings.tr("Bộ mã hóa (Codec)", "Codec")))
        videoControls.addView(
            chipRow(
                items = ExportCodec.values().map { it.id },
                selectedIndex = ExportCodec.values().indexOf(preset.codec)
            ) { idx ->
                preset.codec = ExportCodec.values()[idx]
                updateSummary()
            }
        )

        // Bitrate slider
        val brHeader = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(10) }
        }
        val brTitle = TextView(context).apply {
            text = Strings.tr("Bitrate video", "Video Bitrate")
            setTextColor(FlickyTheme.DIM)
            textSize = 12f
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        bitrateLabel.text = "${preset.bitrateMbps} Mbps"
        brHeader.addView(brTitle)
        brHeader.addView(bitrateLabel)
        videoControls.addView(brHeader)

        bitrateSeek.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(seekBar: SeekBar?, progress: Int, fromUser: Boolean) {
                preset.bitrateMbps = progress + 4
                bitrateLabel.text = "${preset.bitrateMbps} Mbps"
                updateSummary()
            }
            override fun onStartTrackingTouch(seekBar: SeekBar?) {}
            override fun onStopTrackingTouch(seekBar: SeekBar?) {}
        })
        videoControls.addView(bitrateSeek)
        card.addView(videoControls)

        // Audio-only toggle
        val audioControls = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            visibility = if (preset.audioOnly) View.VISIBLE else View.GONE
        }
        audioControls.addView(sectionLabel(Strings.tr("Định dạng âm thanh", "Audio Format")))
        audioControls.addView(
            chipRow(
                items = AudioFormat.values().map { it.id },
                selectedIndex = AudioFormat.values().indexOf(preset.audioFormat)
            ) { idx ->
                preset.audioFormat = AudioFormat.values()[idx]
                updateSummary()
            }
        )

        val audioToggleRow = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = FlickyTheme.rounded(context, FlickyTheme.CARD, FlickyTheme.RADIUS_SM)
            setPadding(dp(12), dp(8), dp(12), dp(8))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(12) }
        }
        val audioToggleLabel = TextView(context).apply {
            text = Strings.tr("Chỉ xuất âm thanh", "Audio-only export")
            setTextColor(FlickyTheme.TEXT)
            textSize = 13f
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        val audioSwitch = Switch(context).apply {
            isChecked = preset.audioOnly
            thumbTintList = android.content.res.ColorStateList.valueOf(FlickyTheme.TRACK_AUDIO)
            trackTintList = android.content.res.ColorStateList.valueOf(FlickyTheme.withAlpha(FlickyTheme.TRACK_AUDIO, 0.38f))
            setOnCheckedChangeListener { _, checked ->
                preset.audioOnly = checked
                videoControls.visibility = if (checked) View.GONE else View.VISIBLE
                audioControls.visibility = if (checked) View.VISIBLE else View.GONE
                updateSummary()
            }
        }
        audioToggleRow.addView(audioToggleLabel)
        audioToggleRow.addView(audioSwitch)
        card.addView(audioToggleRow)
        card.addView(audioControls)

        videoControls.visibility = if (preset.audioOnly) View.GONE else View.VISIBLE
        updateSummary()

        // Action buttons
        val btnRow = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(16) }
        }
        val cancelBtn = TextView(context).apply {
            text = Strings.tr("Hủy", "Cancel")
            setTextColor(FlickyTheme.TEXT)
            textSize = 14f
            gravity = Gravity.CENTER
            background = FlickyTheme.ripple(context, FlickyTheme.RAISED, FlickyTheme.RADIUS_SM, FlickyTheme.BORDER_HI, 1f)
            setPadding(dp(12), dp(11), dp(12), dp(11))
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginEnd = dp(8)
            }
            setOnClickListener { dialog.dismiss() }
        }
        val exportBtn = TextView(context).apply {
            text = Strings.tr("Bắt đầu xuất", "Start Export")
            setTextColor(FlickyTheme.BACK)
            textSize = 14f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            gravity = Gravity.CENTER
            background = FlickyTheme.rippleSpecular(
                context,
                FlickyTheme.ACCENT,
                FlickyTheme.RADIUS_SM,
                FlickyTheme.ACCENT_HI,
                1f,
                FlickyTheme.withAlpha(FlickyTheme.TEXT, 0.30f)
            )
            setPadding(dp(12), dp(11), dp(12), dp(11))
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1.3f)
            setOnClickListener {
                project.exportPreset = preset
                onExportConfirmed(preset)
                dialog.dismiss()
            }
        }
        btnRow.addView(cancelBtn)
        btnRow.addView(exportBtn)
        card.addView(btnRow)

        val scroll = ScrollView(context).apply {
            addView(card)
        }
        dialog.setContentView(scroll)
        dialog.window?.setLayout(
            (context.resources.displayMetrics.widthPixels * 0.92f).toInt(),
            ViewGroup.LayoutParams.WRAP_CONTENT
        )
        dialog.show()
    }

    private fun sectionLabel(text: String): TextView = TextView(context).apply {
        this.text = text
        setTextColor(FlickyTheme.DIM)
        textSize = 12f
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.WRAP_CONTENT
        ).apply {
            topMargin = dp(10)
            bottomMargin = dp(6)
        }
    }

    private fun chipRow(items: List<String>, selectedIndex: Int, onPick: (Int) -> Unit): LinearLayout {
        val row = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
        }
        val chips = mutableListOf<TextView>()
        fun styleChips(active: Int) {
            chips.forEachIndexed { idx, tv ->
                val isSel = idx == active
                tv.setTextColor(if (isSel) FlickyTheme.BACK else FlickyTheme.TEXT)
                tv.typeface = Typeface.create(Typeface.DEFAULT, if (isSel) Typeface.BOLD else Typeface.NORMAL)
                tv.background = FlickyTheme.ripple(
                    context,
                    if (isSel) FlickyTheme.ACCENT else FlickyTheme.CARD,
                    FlickyTheme.RADIUS_SM,
                    if (isSel) FlickyTheme.ACCENT_HI else FlickyTheme.BORDER,
                    1f
                )
            }
        }
        items.forEachIndexed { idx, label ->
            val chip = TextView(context).apply {
                text = label
                textSize = 12.5f
                gravity = Gravity.CENTER
                setPadding(dp(8), dp(9), dp(8), dp(9))
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                    if (idx < items.lastIndex) marginEnd = dp(6)
                }
                setOnClickListener {
                    styleChips(idx)
                    onPick(idx)
                }
            }
            chips.add(chip)
            row.addView(chip)
        }
        styleChips(selectedIndex)
        return row
    }

    private fun dp(v: Int): Int = context.dp(v)
}
