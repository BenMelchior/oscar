package lu.osc.oscar.data

import android.content.Context
import android.content.SharedPreferences
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.SerializationException
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import lu.osc.oscar.data.model.ServerAccount

/** Every server the phone is signed in to and which one the UI shows. */
data class AccountsState(
    val accounts: List<ServerAccount> = emptyList(),
    val activeId: String? = null,
) {
    val active: ServerAccount? get() = accounts.firstOrNull { it.id == activeId }

    fun byId(id: String): ServerAccount? = accounts.firstOrNull { it.id == id }
}

/**
 * The account list in plain `SharedPreferences` (`oscar_accounts`): server URL, instance identity,
 * who is signed in there and whether the session needs renewing. Nothing secret — the refresh
 * tokens are in [TokenStore] under the account ids. Mutations are synchronous so a caller can
 * read the new state right after (the messaging service and the ViewModel factory do).
 */
class AccountStore internal constructor(
    private val prefsProvider: () -> SharedPreferences,
) {
    constructor(context: Context) : this(
        prefsProvider = { context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE) },
    )

    private val prefs: SharedPreferences by lazy(prefsProvider)
    private val json = Json { ignoreUnknownKeys = true }
    private val lock = Any()

    private val _state = MutableStateFlow(load())
    val state: StateFlow<AccountsState> = _state.asStateFlow()

    val accounts: List<ServerAccount> get() = _state.value.accounts
    val active: ServerAccount? get() = _state.value.active

    fun byId(id: String): ServerAccount? = _state.value.byId(id)

    fun byInstance(instanceId: String): ServerAccount? = accounts.firstOrNull { it.instanceId == instanceId }

    fun byUrl(baseUrl: String): ServerAccount? = accounts.firstOrNull { it.baseUrl == baseUrl }

    /** The account of the server behind [url], whether that is its web or its API address. */
    fun byAddress(url: String): ServerAccount? = accounts.firstOrNull { it.webUrl == url || it.baseUrl == url }

    /**
     * Adds the account or, when its `baseUrl` is already listed, replaces that entry while
     * keeping the existing id (the token store and push registry are keyed by it). Returns the
     * stored entry. The active account is left alone; call [setActive] for that.
     */
    fun upsert(account: ServerAccount): ServerAccount =
        synchronized(lock) {
            val current = _state.value
            val existing = current.accounts.firstOrNull { it.baseUrl == account.baseUrl }
            val stored = if (existing != null) account.copy(id = existing.id) else account
            val accounts =
                if (existing != null) {
                    current.accounts.map { if (it.id == existing.id) stored else it }
                } else {
                    current.accounts + stored
                }
            persist(current.copy(accounts = accounts))
            stored
        }

    /** Removing the active account makes the next one active (the previous one at the end). */
    fun remove(id: String) {
        synchronized(lock) {
            val current = _state.value
            val index = current.accounts.indexOfFirst { it.id == id }
            if (index < 0) return
            val accounts = current.accounts.filterNot { it.id == id }
            val activeId =
                when {
                    current.activeId != id -> current.activeId
                    accounts.isEmpty() -> null
                    else -> accounts[index.coerceAtMost(accounts.lastIndex)].id
                }
            persist(AccountsState(accounts, activeId))
        }
    }

    fun setActive(id: String) {
        synchronized(lock) {
            val current = _state.value
            if (current.byId(id) == null || current.activeId == id) return
            persist(current.copy(activeId = id))
        }
    }

    fun markNeedsReauth(id: String) = setReauth(id, true)

    fun clearReauth(id: String) = setReauth(id, false)

    /** The web address a server reported for an account stored without one. */
    fun setWebUrl(
        id: String,
        webUrl: String,
    ) {
        synchronized(lock) {
            val current = _state.value
            val account = current.byId(id) ?: return
            if (account.webUrl == webUrl) return
            persist(current.copy(accounts = current.accounts.map { if (it.id == id) it.copy(webUrl = webUrl) else it }))
        }
    }

    /**
     * The API moved (`ServerResolver.relocatedApi`). Refused (false) when the account is gone or
     * another one already lives at [baseUrl]: there is one account per API URL.
     */
    fun setBaseUrl(
        id: String,
        baseUrl: String,
    ): Boolean =
        synchronized(lock) {
            val current = _state.value
            if (current.byId(id) == null || current.accounts.any { it.baseUrl == baseUrl && it.id != id }) {
                return@synchronized false
            }
            persist(
                current.copy(accounts = current.accounts.map { if (it.id == id) it.copy(baseUrl = baseUrl) else it }),
            )
            true
        }

    private fun setReauth(
        id: String,
        needsReauth: Boolean,
    ) {
        synchronized(lock) {
            val current = _state.value
            val account = current.byId(id) ?: return
            if (account.needsReauth == needsReauth) return
            persist(
                current.copy(
                    accounts = current.accounts.map { if (it.id == id) it.copy(needsReauth = needsReauth) else it },
                ),
            )
        }
    }

    private fun persist(state: AccountsState) {
        prefs
            .edit()
            .putString(KEY_ACCOUNTS, json.encodeToString(ListSerializer(ServerAccount.serializer()), state.accounts))
            .putString(KEY_ACTIVE_ID, state.activeId)
            .apply()
        _state.value = state
    }

    private fun load(): AccountsState {
        val accounts =
            prefs.getString(KEY_ACCOUNTS, null)?.let { text ->
                try {
                    json.decodeFromString(ListSerializer(ServerAccount.serializer()), text)
                } catch (e: SerializationException) {
                    // Unreadable list (a future format?): start empty rather than crash at launch.
                    null
                } catch (e: IllegalArgumentException) {
                    null
                }
            } ?: emptyList()
        val activeId = prefs.getString(KEY_ACTIVE_ID, null)?.takeIf { id -> accounts.any { it.id == id } }
        return AccountsState(accounts, activeId ?: accounts.firstOrNull()?.id)
    }

    internal companion object {
        const val PREFS_NAME = "oscar_accounts"
        const val KEY_ACCOUNTS = "accounts"
        const val KEY_ACTIVE_ID = "active_id"
    }
}
