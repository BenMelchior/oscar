package lu.osc.oscar.ui.settings

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.ApiException
import lu.osc.oscar.data.model.CalDavAccount
import lu.osc.oscar.data.model.CalDavAppPassword
import lu.osc.oscar.data.model.IssuedCalDavAppPassword
import lu.osc.oscar.domain.CalDavSetup
import lu.osc.oscar.domain.userMessage

/** `GET /api/auth/me/caldav`; 503 (CalDAV switched off server-side) is its own state, not an error. */
sealed interface CalDavAccountState {
    data object Loading : CalDavAccountState

    data object Unavailable : CalDavAccountState

    data class Error(
        val message: String,
    ) : CalDavAccountState

    data class Ready(
        val account: CalDavAccount,
    ) : CalDavAccountState
}

data class CalDavSettingsUiState(
    val account: CalDavAccountState = CalDavAccountState.Loading,
    val deviceName: String = "",
    val isIssuing: Boolean = false,
    /** The password just issued; held in memory only until the user taps "Fertig". */
    val issued: IssuedCalDavAppPassword? = null,
    /** Device awaiting the revoke confirmation. */
    val pendingRevoke: CalDavAppPassword? = null,
    val revokingId: String? = null,
    val isRefreshing: Boolean = false,
    val message: String? = null,
) {
    private val useSsl: Boolean
        get() =
            (account as? CalDavAccountState.Ready)?.account?.useSsl
                ?: (issued?.serverUrl?.startsWith("https://") == true)

    /** The DAVx5 login URL for [issued]. */
    val davx5Uri: String? get() = issued?.let { CalDavSetup.davx5Uri(it.serverUrl, useSsl) }
}

sealed interface CalDavSettingsEvent {
    /** Hand the fresh credentials to DAVx5. */
    data class OpenDavx5(
        val uri: String,
        val username: String,
        val password: String,
    ) : CalDavSettingsEvent
}

/** "Kalender-Apps": per-device app passwords for DAVx5 (web `routes/user/caldav.tsx`). */
class CalDavSettingsViewModel(
    private val client: ApiClient,
) : ViewModel() {
    private val _state = MutableStateFlow(CalDavSettingsUiState())
    val state: StateFlow<CalDavSettingsUiState> = _state.asStateFlow()

    private val _events = MutableSharedFlow<CalDavSettingsEvent>(extraBufferCapacity = 1)
    val events: SharedFlow<CalDavSettingsEvent> = _events.asSharedFlow()

    private var started = false

    /** [defaultDeviceName] comes from the screen, which reads it off `Build.MODEL`. */
    fun start(defaultDeviceName: String) {
        if (started) return
        started = true
        _state.update { it.copy(deviceName = defaultDeviceName) }
        viewModelScope.launch { load() }
    }

    fun retry() {
        _state.update { it.copy(account = CalDavAccountState.Loading) }
        viewModelScope.launch { load() }
    }

    fun refresh() {
        viewModelScope.launch {
            _state.update { it.copy(isRefreshing = true) }
            try {
                load()
            } finally {
                _state.update { it.copy(isRefreshing = false) }
            }
        }
    }

    fun consumeMessage() = _state.update { it.copy(message = null) }

    fun showMessage(message: String) = _state.update { it.copy(message = message) }

    fun setDeviceName(name: String) = _state.update { it.copy(deviceName = name) }

    /** Drops the plaintext password from memory. */
    fun dismissIssued() = _state.update { it.copy(issued = null) }

    /** Issues a password; with [handOffToDavx5] the screen then opens DAVx5 with it. */
    fun issue(handOffToDavx5: Boolean) {
        val current = _state.value
        val name = current.deviceName.trim()
        if (current.isIssuing || name.isEmpty()) return
        viewModelScope.launch {
            _state.update { it.copy(isIssuing = true) }
            try {
                val issued = client.issueCalDavAppPassword(name)
                _state.update { it.copy(isIssuing = false, issued = issued) }
                val uri = _state.value.davx5Uri
                if (handOffToDavx5 && uri != null) {
                    _events.emit(CalDavSettingsEvent.OpenDavx5(uri, issued.username, issued.password))
                }
                load()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update {
                    it.copy(isIssuing = false, message = e.userMessage("Gerät konnte nicht eingerichtet werden"))
                }
            }
        }
    }

    fun requestRevoke(device: CalDavAppPassword) = _state.update { it.copy(pendingRevoke = device) }

    fun cancelRevoke() = _state.update { it.copy(pendingRevoke = null) }

    fun confirmRevoke() {
        val device = _state.value.pendingRevoke ?: return
        _state.update { it.copy(pendingRevoke = null, revokingId = device.id) }
        viewModelScope.launch {
            try {
                client.revokeCalDavAppPassword(device.id)
                _state.update { it.copy(revokingId = null, message = "„${device.name}“ wurde entfernt.") }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update {
                    it.copy(revokingId = null, message = e.userMessage("Gerät konnte nicht entfernt werden"))
                }
            }
            // Also after a 404: the device is already gone, the list just has to catch up.
            load()
        }
    }

    private suspend fun load() {
        val result =
            try {
                CalDavAccountState.Ready(client.calDavAccount())
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                if (e.status == 503) CalDavAccountState.Unavailable else CalDavAccountState.Error(e.userMessage())
            } catch (e: Exception) {
                CalDavAccountState.Error(e.userMessage("Kalender-Apps konnten nicht geladen werden"))
            }
        _state.update { state ->
            // A failed background reload keeps the list that is already on screen.
            if (result is CalDavAccountState.Error && state.account is CalDavAccountState.Ready) {
                state.copy(message = result.message)
            } else {
                state.copy(account = result)
            }
        }
    }
}
