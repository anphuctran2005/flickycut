package app.flickycut

import java.util.Locale

/**
 * Bilingual VI / EN localization mirroring FlickyCut's `tr(vi, en)` convention in app/lang.rs.
 */
object Strings {
    var vietnamese: Boolean = detectVietnamese()
        private set

    private fun detectVietnamese(): Boolean {
        val locale = Locale.getDefault()
        return locale.language.equals("vi", ignoreCase = true) ||
            locale.country.equals("VN", ignoreCase = true)
    }

    fun setLanguage(vi: Boolean) {
        vietnamese = vi
    }

    fun toggle(): Boolean {
        vietnamese = !vietnamese
        return vietnamese
    }

    fun tr(vi: String, en: String): String = if (vietnamese) vi else en

    val langBadge: String get() = if (vietnamese) "VI" else "EN"
}
