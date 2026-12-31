package app.flickycut

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.widget.FrameLayout
import android.widget.Toast

/**
 * Main entry point hosting FlickyCut's touch-first navigation:
 * - Home Hub (`HomeScreen`)
 * - Editor Shell (`EditorScreen`)
 * - Export Pro dialog (`ExportDialog`)
 * - System `ACTION_OPEN_DOCUMENT` pickers for media & `.flicky` project files
 */
class MainActivity : Activity() {

    private lateinit var rootContainer: FrameLayout
    private lateinit var recentStore: RecentProjectsStore

    private var activeProject: FlickyProject? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        recentStore = RecentProjectsStore(this)
        rootContainer = FrameLayout(this).apply {
            setBackgroundColor(FlickyTheme.BACK)
        }
        setContentView(rootContainer)

        NativeBridge.current.init(1080, 1920)
        NativeBridge.current.setLanguage(Strings.vietnamese)

        showHome()
    }

    override fun onDestroy() {
        super.onDestroy()
        NativeBridge.current.shutdown()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        if (activeProject != null) {
            showHome()
        } else {
            @Suppress("DEPRECATION")
            super.onBackPressed()
        }
    }

    private fun showHome() {
        activeProject = null
        rootContainer.removeAllViews()
        val home = HomeScreen(
            context = this,
            recentStore = recentStore,
            onToggleLanguage = {
                NativeBridge.current.setLanguage(Strings.toggle())
                showHome()
            },
            onNewProject = { aspect ->
                val proj = FlickyProject.createStarter(
                    aspect = aspect,
                    name = Strings.tr("Dự án ${aspect.id}", "Project ${aspect.id}")
                )
                recentStore.record(proj)
                showEditor(proj)
            },
            onImportMedia = { launchMediaPicker() },
            onOpenProject = { launchProjectPicker() },
            onOpenRecent = { entry ->
                val proj = FlickyProject.createStarter(aspect = entry.aspect, name = entry.name).apply {
                    uri = entry.uri
                }
                showEditor(proj)
            }
        )
        rootContainer.addView(home)
    }

    private fun showEditor(project: FlickyProject) {
        activeProject = project
        rootContainer.removeAllViews()
        val editor = EditorScreen(
            context = this,
            project = project,
            onBackHome = { showHome() },
            onToggleLanguage = {
                NativeBridge.current.setLanguage(Strings.toggle())
                showEditor(project)
            },
            onExportClick = {
                ExportDialog(this, project) { preset ->
                    val status = NativeBridge.current.renderExport(
                        project.toJsonString(),
                        preset,
                        "FlickyCut_${project.name}.mp4"
                    )
                    val msg = if (status == NativeBridge.FC_OK) {
                        Strings.tr("Đã bắt đầu xuất video.", "Export started.")
                    } else {
                        NativeBridge.current.lastError()
                    }
                    Toast.makeText(this, msg, Toast.LENGTH_LONG).show()
                }.show()
            }
        )
        rootContainer.addView(editor)
    }

    private fun launchMediaPicker() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
            putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("video/*", "image/*", "audio/*"))
            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        }
        startActivityForResult(intent, REQ_IMPORT_MEDIA)
    }

    private fun launchProjectPicker() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
        }
        startActivityForResult(intent, REQ_OPEN_PROJECT)
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        if (resultCode != RESULT_OK || data == null) return

        when (requestCode) {
            REQ_IMPORT_MEDIA -> {
                val uris = mutableListOf<Uri>()
                data.clipData?.let { cd ->
                    for (i in 0 until cd.itemCount) {
                        uris.add(cd.getItemAt(i).uri)
                    }
                } ?: data.data?.let { uris.add(it) }

                if (uris.isEmpty()) return
                val proj = FlickyProject(
                    name = displayName(uris.first()).substringBeforeLast('.'),
                    aspect = Aspect.WIDE
                )
                var cursorTicks = 0L
                uris.forEachIndexed { index, uri ->
                    val name = displayName(uri)
                    val dur = FlickyTime.secToTicks(5.0)
                    proj.media.add(MediaItem(index + 1, uri.toString(), name, dur, 1920, 1080))
                    proj.clips.add(Clip(100 + index, index + 1, name, cursorTicks, dur))
                    cursorTicks += dur
                }
                recentStore.record(proj)
                showEditor(proj)
            }
            REQ_OPEN_PROJECT -> {
                val uri = data.data ?: return
                runCatching {
                    val raw = contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }
                        ?: error("Cannot open stream")
                    val proj = FlickyProject.fromJson(raw, uri.toString())
                    recentStore.record(proj)
                    showEditor(proj)
                }.onFailure { err ->
                    Toast.makeText(
                        this,
                        Strings.tr("Không thể mở .flicky: ${err.message}", "Failed to open .flicky: ${err.message}"),
                        Toast.LENGTH_LONG
                    ).show()
                }
            }
        }
    }

    private fun displayName(uri: Uri): String {
        runCatching {
            contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst()) {
                    val idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) return c.getString(idx)
                }
            }
        }
        return uri.lastPathSegment?.substringAfterLast('/') ?: "media"
    }

    companion object {
        private const val REQ_IMPORT_MEDIA = 1001
        private const val REQ_OPEN_PROJECT = 1002
    }
}
