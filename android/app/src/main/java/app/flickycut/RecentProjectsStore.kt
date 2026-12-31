package app.flickycut

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

data class RecentProjectEntry(
    val id: String,
    val name: String,
    val aspect: Aspect,
    val durationTicks: Long,
    val updatedAtMs: Long,
    val uri: String? = null
)

/**
 * SharedPreferences store for recent projects on the Home Hub.
 */
class RecentProjectsStore(context: Context) {
    private val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun list(): List<RecentProjectEntry> {
        val raw = prefs.getString(KEY_ITEMS, null) ?: return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            buildList {
                for (i in 0 until arr.length()) {
                    val o = arr.optJSONObject(i) ?: continue
                    add(
                        RecentProjectEntry(
                            id = o.optString("id"),
                            name = o.optString("name", "Project"),
                            aspect = Aspect.fromId(o.optString("aspect", "16:9")),
                            durationTicks = o.optLong("duration", FlickyTime.secToTicks(10.0)),
                            updatedAtMs = o.optLong("updated_at", 0L),
                            uri = o.optString("uri").ifBlank { null }
                        )
                    )
                }
            }
        }.getOrDefault(emptyList())
    }

    fun record(project: FlickyProject) {
        val id = project.uri ?: "${project.name}_${project.aspect.id}"
        val next = mutableListOf(
            RecentProjectEntry(
                id = id,
                name = project.name,
                aspect = project.aspect,
                durationTicks = project.durationTicks(),
                updatedAtMs = System.currentTimeMillis(),
                uri = project.uri
            )
        )
        list().filterNot { it.id == id }.take(MAX_ITEMS - 1).forEach(next::add)
        val arr = JSONArray()
        next.forEach { entry ->
            arr.put(JSONObject().apply {
                put("id", entry.id)
                put("name", entry.name)
                put("aspect", entry.aspect.id)
                put("duration", entry.durationTicks)
                put("updated_at", entry.updatedAtMs)
                if (!entry.uri.isNullOrBlank()) put("uri", entry.uri)
            })
        }
        prefs.edit().putString(KEY_ITEMS, arr.toString()).apply()
    }

    companion object {
        private const val PREFS_NAME = "flickycut_recent"
        private const val KEY_ITEMS = "items_v1"
        private const val MAX_ITEMS = 12
    }
}
