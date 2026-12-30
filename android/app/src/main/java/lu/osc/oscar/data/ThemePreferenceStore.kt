package lu.osc.oscar.data

import android.content.Context
import android.content.SharedPreferences
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** Hell / Dunkel / System — the Expo `ThemeSegmentedControl` choices. */
enum class AppTheme(
    val key: String,
) {
    LIGHT("light"),
    DARK("dark"),
    SYSTEM("system"),
    ;

    companion object {
        fun fromKey(key: String?): AppTheme = entries.firstOrNull { it.key == key } ?: SYSTEM
    }
}

/**
 * The theme choice is not sensitive, so plain SharedPreferences is the right tool —
 * Tokens are sealed separately by [TokenStore].
 */
class ThemePreferenceStore(
    context: Context,
) {
    private val prefs: SharedPreferences =
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    private val _theme = MutableStateFlow(AppTheme.fromKey(prefs.getString(KEY_THEME, null)))
    val theme: StateFlow<AppTheme> = _theme.asStateFlow()

    fun setTheme(theme: AppTheme) {
        prefs.edit().putString(KEY_THEME, theme.key).apply()
        _theme.value = theme
    }

    private companion object {
        const val PREFS_NAME = "oscar_prefs"
        const val KEY_THEME = "theme"
    }
}
