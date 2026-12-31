package lu.osc.oscar.ui.login

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import lu.osc.oscar.data.AccountStore
import lu.osc.oscar.data.AlarmResponseRoundsStore
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.ClientRegistry
import lu.osc.oscar.data.ServerResolver
import lu.osc.oscar.data.ServerUrl
import lu.osc.oscar.data.model.DemoInfo
import lu.osc.oscar.data.model.InstanceInfo
import lu.osc.oscar.data.model.ServerAccount
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.PushTarget
import lu.osc.oscar.domain.userMessage
import lu.osc.oscar.push.PushRegistrar
import lu.osc.oscar.ui.navigation.AppRouter
import lu.osc.oscar.ui.navigation.MainTab
import lu.osc.oscar.ui.navigation.PendingNavigation
import java.util.UUID

/**
 * One immutable state object, not a scatter of independent fields that can
 * disagree with each other.
 */
data class SessionUiState(
    val isLoading: Boolean = true,
    val user: User? = null,
    /** The account [user] belongs to; set together with it. */
    val account: ServerAccount? = null,
    /** Every stored account, mirrored from `AccountStore` for the lists and the header menu. */
    val accounts: List<ServerAccount> = emptyList(),
    /** Server step passed: the normalised origin and what `/api/public/instance` said. */
    val pendingBaseUrl: String? = null,
    val pendingServer: InstanceInfo? = null,
    val awaitingCodeFor: String? = null,
    /** Login in reauth mode: the server step is skipped and this entry is re-logged. */
    val reauthAccount: ServerAccount? = null,
    /** "Server hinzufügen" while signed in: the login shows on top of the session. */
    val isAddingAccount: Boolean = false,
    /**
     * An address handed in from outside (`oscar://add-server`), already being checked: the login
     * screen puts it into its address field and calls `consumeRequestedServer`.
     */
    val requestedServer: String? = null,
    val isSending: Boolean = false,
    val errorMessage: String? = null,
    /** Raw avatar bytes, reloaded when `hasAvatar` flips or [avatarVersion] changes. */
    val avatar: ByteArray? = null,
    val avatarVersion: Int = 0,
    /**
     * Bumped on every sign-in. Keys the signed-in subtree together with the account id, so a
     * re-login of the active URL (same id, possibly another user) rebuilds it as a switch does.
     */
    val sessionGeneration: Int = 0,
    /**
     * The signed-in server's demo login, when it is a public demo (`demo` in
     * `/api/public/instance`). Drives the banner and the "Demo-Alarm auslösen" action. Held in
     * memory only: it is re-read from the server on every sign-in, never stored with the account.
     */
    val activeDemo: DemoInfo? = null,
) {
    /** What the signed-in subtree and its ViewModel store are keyed by. */
    val sessionKey: String? get() = account?.let { "${it.id}#$sessionGeneration" }

    val isSignedIn: Boolean get() = user != null && account != null

    /** The login is shown: either nobody is signed in, or a login runs on top of the session. */
    val showsLogin: Boolean get() = !isSignedIn || isAddingAccount || reauthAccount != null

    /** Accounts other than the signed-in one, for the header menu. */
    val otherAccounts: List<ServerAccount> get() = accounts.filter { it.id != account?.id }
}

/** One-shot requests to the Activity (which owns the permission prompt). */
sealed interface SessionEvent {
    data object RegisterPush : SessionEvent
}

/**
 * Sessions of every stored server account; one of them is active and drives the UI. The
 * three-step login (server → email → code) runs against a throwaway client until the account is
 * stored; `ClientRegistry` then owns the client for good.
 */
class SessionViewModel(
    private val accountStore: AccountStore,
    private val registry: ClientRegistry,
    private val pushRegistrar: PushRegistrar,
    private val router: AppRouter,
    /** Open feedback rounds behind the full-screen overlay and the dashboard box. */
    private val alarmResponseRounds: AlarmResponseRoundsStore,
) : ViewModel() {
    private val _state = MutableStateFlow(SessionUiState(accounts = accountStore.accounts))
    val state: StateFlow<SessionUiState> = _state.asStateFlow()

    // A buffered channel, not a SharedFlow: an event raised while the Activity is stopped or
    // being recreated waits for the next collector instead of being dropped.
    private val _events = Channel<SessionEvent>(Channel.BUFFERED)
    val events: Flow<SessionEvent> = _events.receiveAsFlow()

    private var pushJob: Job? = null
    private var roundsJob: Job? = null

    /** The restore of the active account; a switch or removal replaces it. */
    private var sessionJob: Job? = null

    /** Login requests in flight (server check, code request, verify); a cancel aborts them. */
    private var loginJob: Job? = null

    /** Reads the signed-in server's instance info for [SessionUiState.activeDemo]. */
    private var demoJob: Job? = null

    /** A push tap waiting for its account's login; see [handlePush]. */
    private var deferredPush: Pair<String, PushTarget>? = null

    private val resolver = ServerResolver(registry)

    /** The API address the last server step resolved, with the web address it came from. */
    private var resolvedWebUrl: Pair<String, String?>? = null

    /** When each account's web app was last asked where its API lives; see [onUnreachable]. */
    private val relocationChecks = mutableMapOf<String, Long>()

    private val activeId: String? get() = accountStore.state.value.activeId

    init {
        viewModelScope.launch {
            accountStore.state.collect { accounts -> _state.update { it.copy(accounts = accounts.accounts) } }
        }
        viewModelScope.launch {
            registry.forcedSignOut.collect { accountId -> onForcedSignOut(accountId) }
        }
        viewModelScope.launch {
            registry.unreachable.collect { accountId -> onUnreachable(accountId) }
        }
        restoreActive()
    }

    // ---- restore / switch ---------------------------------------------------

    private fun restoreActive() {
        sessionJob?.cancel()
        sessionJob = viewModelScope.launch { restore() }
    }

    private suspend fun restore() {
        val account = accountStore.active
        if (account == null) {
            _state.update { it.copy(isLoading = false, user = null, account = null) }
            return
        }
        if (account.needsReauth) {
            showReauth(account, message = null)
            return
        }
        val client = registry.client(account)
        val restored = client.restoreSession()
        val user =
            if (restored) {
                try {
                    client.me()
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    null
                }
            } else {
                null
            }
        if (user != null) {
            didSignIn(account, user)
            return
        }
        // A refused refresh already arrived through `forcedSignOut` and marked the account.
        // Anything else (offline, a 5xx on /me) keeps the token: the login shows for this
        // account with the reason, and the next launch restores it as usual.
        val stored = accountStore.byId(account.id) ?: return
        if (!stored.needsReauth) {
            showReauth(stored, message = if (client.hasSession()) "Keine Verbindung zum Server." else null)
        }
    }

    private fun showReauth(
        account: ServerAccount,
        message: String?,
    ) {
        _state.update {
            it.copy(
                isLoading = false,
                user = null,
                account = null,
                reauthAccount = account,
                pendingBaseUrl = account.baseUrl,
                pendingServer = InstanceInfo(id = account.instanceId, name = account.instanceName),
                awaitingCodeFor = null,
                isAddingAccount = false,
                isSending = false,
                errorMessage = message,
                avatar = null,
                activeDemo = null,
            )
        }
        loadReauthServer(account)
    }

    /**
     * The reauth login skips the server step, so its instance info is synthesised from the stored
     * entry. Read the real one in the background, so a demo server (whose nightly reset ends every
     * session) still offers the one-tap demo sign-in. Failure keeps the synthesised info.
     */
    private fun loadReauthServer(account: ServerAccount) {
        loginJob?.cancel()
        loginJob =
            viewModelScope.launch {
                val info =
                    try {
                        registry.instanceInfo(account.baseUrl)
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Exception) {
                        return@launch
                    }
                if (info.id != account.instanceId) return@launch
                _state.update {
                    if (it.reauthAccount?.id == account.id && it.awaitingCodeFor == null) {
                        it.copy(pendingServer = it.pendingServer?.copy(demo = info.demo))
                    } else {
                        it
                    }
                }
            }
    }

    /**
     * Makes [accountId] the active account: the signed-in subtree is rebuilt, router and
     * feedback rounds are reset, and the account's session is restored (login in reauth mode
     * when its token is gone). Returns false for an unknown id.
     */
    fun switchTo(accountId: String): Boolean {
        val account = accountStore.byId(accountId) ?: return false
        if (account.id == activeId && _state.value.isSignedIn) {
            if (_state.value.showsLogin) cancelLogin()
            return true
        }
        if (account.needsReauth) {
            // Re-login of a background account: the current session stays until it succeeds.
            if (_state.value.isSignedIn) {
                _state.update {
                    it.copy(
                        reauthAccount = account,
                        pendingBaseUrl = account.baseUrl,
                        pendingServer = InstanceInfo(id = account.instanceId, name = account.instanceName),
                        awaitingCodeFor = null,
                        isAddingAccount = false,
                        errorMessage = null,
                    )
                }
                loadReauthServer(account)
                return true
            }
            accountStore.setActive(account.id)
            showReauth(account, message = null)
            return true
        }
        loginJob?.cancel()
        leaveSession()
        accountStore.setActive(account.id)
        _state.value = SessionUiState(isLoading = true, accounts = accountStore.accounts)
        restoreActive()
        return true
    }

    /**
     * A tapped push for [accountId]: switches to it when needed. Returns whether [target] may be
     * routed now; when that account first needs a new login, the target waits for it instead
     * of being opened against the server that is still on screen.
     */
    fun handlePush(
        accountId: String,
        target: PushTarget,
    ): Boolean {
        if (accountId == activeId && (_state.value.isSignedIn || _state.value.isLoading)) return true
        val account = accountStore.byId(accountId) ?: return false
        if (account.needsReauth && _state.value.isSignedIn) {
            deferredPush = accountId to target
            switchTo(accountId)
            return false
        }
        return switchTo(accountId)
    }

    /** Routes a push target into the signed-in subtree (the pending-destination buffer). */
    fun deliver(target: PushTarget) {
        when (target) {
            is PushTarget.InterventionDetail -> {
                router.push(PendingNavigation.OpenIntervention(target.alarmId))
            }

            PushTarget.Interventions -> {
                router.push(PendingNavigation.SelectTab(MainTab.INTERVENTIONS))
            }

            is PushTarget.ActivitySurvey -> {
                router.push(PendingNavigation.OpenActivitySurvey(target.activityId))
            }

            is PushTarget.AlarmResponse -> {
                // The detail opens underneath; the overlay takes the answer on top of it. After
                // a switch the sign-in refresh reloads the rounds; this covers the active server.
                router.push(PendingNavigation.OpenIntervention(target.alarmId))
                refreshAlarmResponseRounds()
            }

            PushTarget.None -> {
                Unit
            }
        }
    }

    // ---- login: server → email → code -------------------------------------

    /** "Server hinzufügen": the login shows on top of the current session, at the server step. */
    fun addAccount() {
        loginJob?.cancel()
        _state.update {
            it.copy(
                isAddingAccount = true,
                reauthAccount = null,
                pendingBaseUrl = null,
                pendingServer = null,
                awaitingCodeFor = null,
                isSending = false,
                errorMessage = null,
            )
        }
    }

    /** Back to the session from an add / re-login shown on top of it. */
    fun cancelLogin() {
        loginJob?.cancel()
        deferredPush = null
        _state.update {
            it.copy(
                isAddingAccount = false,
                reauthAccount = null,
                pendingBaseUrl = null,
                pendingServer = null,
                awaitingCodeFor = null,
                isSending = false,
                errorMessage = null,
            )
        }
    }

    /** "Anderes Konto verwenden" from the signed-out reauth login: a fresh server step. */
    fun leaveReauth() {
        loginJob?.cancel()
        _state.update {
            it.copy(
                reauthAccount = null,
                pendingBaseUrl = null,
                pendingServer = null,
                awaitingCodeFor = null,
                isSending = false,
                errorMessage = null,
            )
        }
    }

    /**
     * `oscar://add-server?url=…` (the QR code in the web app). An instance that already has an
     * account here goes on screen; any other opens the login with the address filled in and
     * checked. Nothing is signed in without the user's email and code.
     */
    fun addServerFromLink(address: String) {
        val url = ServerUrl.normalize(address) ?: return
        viewModelScope.launch {
            // A cold-start link must not race the stored-session restore.
            sessionJob?.join()
            val known = accountStore.byAddress(url)
            if (known != null) {
                switchTo(known.id)
                return@launch
            }
            if (_state.value.isSignedIn) addAccount() else leaveReauth()
            _state.update { it.copy(requestedServer = address) }
            checkServer(address)
        }
    }

    /** The login screen took [SessionUiState.requestedServer] into its address field. */
    fun consumeRequestedServer() {
        _state.update { it.copy(requestedServer = null) }
    }

    /** Server step: find the API behind the address (`ServerResolver`) and ask it who it is. */
    fun checkServer(raw: String) {
        val address = ServerUrl.normalize(raw)
        if (address == null) {
            _state.update { it.copy(errorMessage = "Ungültige Adresse. Erwartet wird z. B. oscar.feuerwehr.example") }
            return
        }
        loginJob?.cancel()
        loginJob =
            viewModelScope.launch {
                _state.update { it.copy(isSending = true, errorMessage = null) }
                try {
                    val server = resolver.resolve(address)
                    resolvedWebUrl = server.apiUrl to server.webUrl
                    _state.update {
                        it.copy(
                            isSending = false,
                            pendingBaseUrl = server.apiUrl,
                            pendingServer = server.info,
                            awaitingCodeFor = null,
                        )
                    }
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    _state.update { it.copy(isSending = false, errorMessage = e.userMessage()) }
                }
            }
    }

    /** "Anderen Server verwenden": back to the server step. */
    fun resetServer() {
        if (_state.value.reauthAccount != null) return
        loginJob?.cancel()
        _state.update {
            it.copy(
                pendingBaseUrl = null,
                pendingServer = null,
                awaitingCodeFor = null,
                isSending = false,
                errorMessage = null,
            )
        }
    }

    fun requestCode(email: String) {
        val baseUrl = _state.value.pendingBaseUrl ?: return
        loginJob?.cancel()
        loginJob =
            viewModelScope.launch {
                _state.update { it.copy(isSending = true, errorMessage = null) }
                try {
                    loginClient(baseUrl).login(email)
                    _state.update { it.copy(isSending = false, awaitingCodeFor = email) }
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    _state.update { it.copy(isSending = false, errorMessage = e.userMessage()) }
                }
            }
    }

    /** Back from the code step to the email step ("Andere E-Mail verwenden"). */
    fun resetLogin() {
        loginJob?.cancel()
        _state.update { it.copy(awaitingCodeFor = null, isSending = false, errorMessage = null) }
    }

    fun verifyCode(code: String) {
        val email = _state.value.awaitingCodeFor ?: return
        signIn(email) { client -> client.verify(email, code) }
    }

    /**
     * "Als Demo-Admin anmelden": the normal login → verify, with the published code. The demo
     * email shares one per-email login throttle among all visitors, and the backend's demo verify
     * needs no prior login, so a failed login request (429 or otherwise) is ignored.
     */
    fun signInAsDemo() {
        val demo = _state.value.pendingServer?.demo ?: return
        signIn(demo.loginEmail) { client ->
            try {
                client.login(demo.loginEmail)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // Ignored on purpose, see above; verify reports any real failure.
            }
            client.verify(demo.loginEmail, demo.loginCode)
        }
    }

    /**
     * The login steps run on a throwaway client under a temporary id, so the new refresh token
     * never overwrites an existing entry's token before that session was logged out
     * ([signIn] moves it under the account's id on success).
     */
    private fun loginClient(baseUrl: String): ApiClient = registry.newClient("login:" + UUID.randomUUID(), baseUrl)

    private fun signIn(
        email: String,
        block: suspend (ApiClient) -> User,
    ) {
        val current = _state.value
        val baseUrl = current.pendingBaseUrl ?: return
        val info = current.pendingServer ?: return
        loginJob?.cancel()
        loginJob =
            viewModelScope.launch {
                _state.update { it.copy(isSending = true, errorMessage = null) }
                try {
                    val client = loginClient(baseUrl)
                    val user = block(client)
                    val existing = accountStore.byUrl(baseUrl)
                    if (existing != null && !existing.needsReauth && existing.userId != user.id) {
                        // Re-login of a listed server as another user: the backend reassigns the
                        // device token only when its previous owner has no live refresh token
                        // (B11), so that session ends first. Best effort, bounded. Skipped for the
                        // same user: the server's logout revokes every session of that user,
                        // which would include the one just created.
                        try {
                            withTimeoutOrNull(REMOVE_TIMEOUT_MS) { registry.client(existing).logout() }
                        } catch (e: CancellationException) {
                            throw e
                        } catch (e: Exception) {
                            // Ignored on purpose, see above.
                        }
                    }
                    val id = existing?.id ?: UUID.randomUUID().toString()
                    // A reauth login skipped the server step; a re-login by API address keeps
                    // the web address the entry already had.
                    val webUrl =
                        current.reauthAccount?.webUrl
                            ?: resolvedWebUrl?.takeIf { it.first == baseUrl }?.second
                            ?: existing?.webUrl
                    registry.adoptSession(from = client.accountId, to = id)
                    val account =
                        accountStore.upsert(
                            ServerAccount(
                                id = id,
                                baseUrl = baseUrl,
                                instanceId = info.id,
                                instanceName = info.name,
                                userId = user.id,
                                email = user.email ?: email,
                                userName = user.name,
                                needsReauth = false,
                                webUrl = webUrl,
                            ),
                        )
                    // The cached client (if any) holds the previous session's access token.
                    registry.drop(account.id)
                    pushRegistrar.forget(account.id)
                    if (_state.value.isSignedIn) leaveSession()
                    accountStore.setActive(account.id)
                    // A full server step just read the instance; a reauth login synthesised it.
                    didSignIn(account, user, demo = info.demo, demoKnown = current.reauthAccount == null)
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    _state.update { it.copy(isSending = false, errorMessage = e.userMessage()) }
                }
            }
    }

    /**
     * [demoKnown]: [demo] comes from a fresh `/api/public/instance` of this server; otherwise it
     * is read in the background.
     */
    private fun didSignIn(
        account: ServerAccount,
        user: User,
        demo: DemoInfo? = null,
        demoKnown: Boolean = false,
    ) {
        _state.value =
            SessionUiState(
                isLoading = false,
                user = user,
                account = account,
                accounts = accountStore.accounts,
                sessionGeneration = _state.value.sessionGeneration + 1,
                activeDemo = demo,
            )
        if (!demoKnown) loadActiveDemo(account)
        onSignedIn()
        // A push tap that had to wait for this account's login (behaviour 8).
        deferredPush?.takeIf { it.first == account.id }?.let { deliver(it.second) }
        deferredPush = null
    }

    // ---- signed-in --------------------------------------------------------

    /** Settings screens hand back the `UserResponse` the backend returned. */
    fun updateUser(user: User) {
        val previous = _state.value.user
        _state.update { it.copy(user = user) }
        if (previous?.hasAvatar != user.hasAvatar) reloadAvatar()
        // Keep the Konten entry current (email change, renamed user).
        val account = _state.value.account ?: return
        val synced = account.copy(email = user.email ?: account.email, userName = user.name)
        if (synced != account) {
            val stored = accountStore.upsert(synced)
            _state.update { it.copy(account = stored) }
        }
    }

    fun refreshUser() {
        val client = activeClient() ?: return
        viewModelScope.launch {
            try {
                updateUser(client.me())
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // Keep the user we have; the failing screen shows its own error.
            }
        }
    }

    fun reloadAvatar() {
        val client = activeClient() ?: return
        viewModelScope.launch {
            val hasAvatar = _state.value.user?.hasAvatar == true
            val bytes =
                if (!hasAvatar) {
                    null
                } else {
                    try {
                        client.avatar()
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Exception) {
                        null
                    }
                }
            _state.update { it.copy(avatar = bytes, avatarVersion = it.avatarVersion + 1) }
        }
    }

    /** Whether the signed-in server is a demo; a failure (offline) leaves it at "no". */
    private fun loadActiveDemo(account: ServerAccount) {
        demoJob?.cancel()
        demoJob =
            viewModelScope.launch {
                val info =
                    try {
                        registry.client(account).instanceInfo()
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Exception) {
                        return@launch
                    }
                // A stored URL that now reaches a different backend is not this account's server.
                if (info.id != account.instanceId) return@launch
                _state.update { if (it.account?.id == account.id) it.copy(activeDemo = info.demo) else it }
                // An account stored without a web address (by an older version, or added by API
                // address) gets the one the server reports.
                if (account.webUrl == null) {
                    info.webUrl?.let { ServerUrl.normalize(it) }?.let { accountStore.setWebUrl(account.id, it) }
                }
            }
    }

    /**
     * A request of [accountId] did not reach its server. When the account knows its web address,
     * the web app is asked (at most every ten minutes per account) where the API lives now, and
     * it is followed there only when it is the same instance (`ServerResolver.relocatedApi`).
     * The refresh token stays under the account id; the client and the push registration are
     * redone against the new address.
     */
    private suspend fun onUnreachable(accountId: String) {
        val account = accountStore.byId(accountId)?.takeIf { it.webUrl != null } ?: return
        val now = System.currentTimeMillis()
        val last = relocationChecks[accountId]
        if (last != null && now - last < RELOCATION_CHECK_INTERVAL_MS) return
        relocationChecks[accountId] = now
        val api = resolver.relocatedApi(account) ?: return
        // Still the same entry, still at the address that failed.
        if (accountStore.byId(accountId)?.baseUrl != account.baseUrl) return
        if (!accountStore.setBaseUrl(accountId, api)) return
        registry.drop(accountId)
        pushRegistrar.forget(accountId)
        if (accountId == activeId && accountStore.byId(accountId)?.needsReauth == false) {
            restoreActive()
        }
        pushRegistrar.registerEverywhere()
    }

    private fun activeClient(): ApiClient? = _state.value.account?.let(registry::client)

    /**
     * Removes the account: push token and session on that server (best effort, bounded), the
     * local token, the entry. The FCM token is deleted only when no account is left. Removing
     * the active account switches to the next one, or to the login screen.
     */
    fun removeAccount(
        id: String,
        serverAlreadyDone: Boolean = false,
    ) {
        val account = accountStore.byId(id) ?: return
        val wasActive = id == activeId
        if (wasActive) {
            loginJob?.cancel()
            leaveSession()
            _state.value = SessionUiState(isLoading = true, accounts = accountStore.accounts)
        }
        viewModelScope.launch {
            // Best effort and bounded: the server also drops every device of the account on
            // logout, so a slow or failing cleanup must never stop the removal itself.
            // Skipped after an account deletion: the user no longer exists server-side.
            if (!serverAlreadyDone) {
                try {
                    withTimeoutOrNull(REMOVE_TIMEOUT_MS) {
                        val client = registry.client(account)
                        pushRegistrar.unregister(id)
                        client.logout()
                    }
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    // Ignored on purpose, see above.
                }
            }
            registry.newClient(id, account.baseUrl).clearSession()
            registry.drop(id)
            accountStore.remove(id)
            pushRegistrar.deleteTokenIfNoAccounts()
            if (wasActive) restoreActive()
        }
    }

    /** The active account was deleted on the server: only the local traces go. */
    fun accountDeleted() {
        val id = activeId ?: return
        removeAccount(id, serverAlreadyDone = true)
    }

    /** Header "Abmelden": removes the active account. */
    fun signOut() {
        val id = activeId ?: return
        removeAccount(id)
    }

    /**
     * Reloads the open feedback rounds, which shows the full-screen overlay when one is still
     * unanswered. Called on sign-in, on every foreground and on an `AlarmResponse` push tap or
     * `oscar://alarm-response/…` link; a newer call replaces one still running.
     */
    fun refreshAlarmResponseRounds() {
        if (!_state.value.isSignedIn) return
        roundsJob?.cancel()
        roundsJob = viewModelScope.launch { alarmResponseRounds.refresh() }
    }

    private fun onSignedIn() {
        reloadAvatar()
        // 1.5 s after sign-in the Activity asks for notification permission and registers the
        // token on every account.
        pushJob?.cancel()
        pushJob =
            viewModelScope.launch {
                delay(PUSH_REGISTRATION_DELAY_MS)
                _events.send(SessionEvent.RegisterPush)
            }
        refreshAlarmResponseRounds()
    }

    /** Stops everything bound to the active session; nothing of it may leak into the next one. */
    private fun leaveSession() {
        sessionJob?.cancel()
        pushJob?.cancel()
        roundsJob?.cancel()
        demoJob?.cancel()
        alarmResponseRounds.clear()
        router.reset()
    }

    /** The server refused the account's refresh token (or revoked the session). */
    private suspend fun onForcedSignOut(accountId: String) {
        accountStore.markNeedsReauth(accountId)
        pushRegistrar.forget(accountId)
        val account = accountStore.byId(accountId) ?: return
        if (accountId != activeId) return
        if (_state.value.account?.id == accountId || _state.value.isLoading) {
            loginJob?.cancel()
            leaveSession()
            showReauth(account, message = null)
        }
    }

    private companion object {
        const val PUSH_REGISTRATION_DELAY_MS = 1_500L
        const val REMOVE_TIMEOUT_MS = 5_000L
        const val RELOCATION_CHECK_INTERVAL_MS = 600_000L
    }
}
