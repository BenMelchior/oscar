package lu.osc.oscar

import android.app.Application
import lu.osc.oscar.data.AccountStore
import lu.osc.oscar.data.AlarmResponseRoundsStore
import lu.osc.oscar.data.ClientRegistry
import lu.osc.oscar.data.SessionManager
import lu.osc.oscar.data.ThemePreferenceStore
import lu.osc.oscar.data.TokenStore
import lu.osc.oscar.push.NotificationChannels
import lu.osc.oscar.push.PushRegistrar
import lu.osc.oscar.ui.navigation.AppRouter
import java.io.File

/**
 * Poor-man's DI. Swap for Hilt or Koin when the graph grows past this — but keep
 * one [ClientRegistry], because every ApiClient in it owns its account's in-memory
 * access token.
 */
class AppContainer(
    val accountStore: AccountStore,
    val clientRegistry: ClientRegistry,
    val sessionManager: SessionManager,
    val tokenStore: TokenStore,
    val themeStore: ThemePreferenceStore,
    val pushRegistrar: PushRegistrar,
    val router: AppRouter,
    val alarmResponseRounds: AlarmResponseRoundsStore,
)

class OscarApplication : Application() {
    val container: AppContainer by lazy {
        val tokenStore = TokenStore(this)
        val accountStore = AccountStore(this)
        val clientRegistry = ClientRegistry(tokenStore)
        val sessionManager = SessionManager(accountStore, clientRegistry)
        AppContainer(
            accountStore = accountStore,
            clientRegistry = clientRegistry,
            sessionManager = sessionManager,
            tokenStore = tokenStore,
            themeStore = ThemePreferenceStore(this),
            pushRegistrar = PushRegistrar(this, accountStore, clientRegistry),
            router = AppRouter(),
            alarmResponseRounds = AlarmResponseRoundsStore(sessionManager),
        )
    }

    override fun onCreate() {
        super.onCreate()
        NotificationChannels.ensure(this)
        purgeLegacyTileCache()
    }

    /**
     * Older versions loaded Mapnik tiles straight from OpenStreetMap into this cache, so it holds
     * incident locations of past alarms. Tiles now come through the backend under another source
     * name; the old ones would only sit there unused, so the cache is emptied once.
     */
    private fun purgeLegacyTileCache() {
        val prefs = getSharedPreferences("housekeeping", MODE_PRIVATE)
        if (prefs.getBoolean(KEY_TILE_CACHE_PURGED, false)) return
        Thread {
            val cleared = File(cacheDir, "osmdroid").let { !it.exists() || it.deleteRecursively() }
            if (cleared) prefs.edit().putBoolean(KEY_TILE_CACHE_PURGED, true).apply()
        }.start()
    }

    private companion object {
        const val KEY_TILE_CACHE_PURGED = "legacy_tile_cache_purged"
    }
}
