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
import lu.osc.oscar.data.AppTheme
import lu.osc.oscar.data.ThemePreferenceStore
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.userMessage

data class SettingsUiState(
    val theme: AppTheme = AppTheme.SYSTEM,
    val email: String = "",
    val savedEmail: String = "",
    val isSavingEmail: Boolean = false,
    val isSendingTest: Boolean = false,
    val isUploadingAvatar: Boolean = false,
    val isDeletingAccount: Boolean = false,
    val isExporting: Boolean = false,
    /** From `/api/public/instance`; blank until loaded or when the operator set none. */
    val privacyUrl: String = "",
    val imprintUrl: String = "",
    /** The downloaded export, held in memory until the member has picked where to save it. */
    val exportJson: String? = null,
    /** Transient text for the snackbar (success or error). */
    val message: String? = null,
) {
    private val trimmed: String get() = email.trim()
    val emailDirty: Boolean get() = trimmed != savedEmail.trim()
    val emailLooksValid: Boolean
        get() {
            if (trimmed.isEmpty() || !trimmed.contains('@')) return false
            val domain = trimmed.substringAfter('@', "")
            return Regex("\\.[^.\\s@]+$").containsMatchIn(domain)
        }
}

sealed interface SettingsEvent {
    data class UserUpdated(
        val user: User,
    ) : SettingsEvent

    data object AvatarChanged : SettingsEvent

    /** The server deleted the account; the session removes it from this device. */
    data object AccountDeleted : SettingsEvent
}

/** `SettingsScreen.tsx`: theme, test push, email change (session revoked → sign out), avatar. */
class SettingsViewModel(
    private val client: ApiClient,
    private val themeStore: ThemePreferenceStore,
) : ViewModel() {
    private val _state = MutableStateFlow(SettingsUiState(theme = themeStore.theme.value))
    val state: StateFlow<SettingsUiState> = _state.asStateFlow()

    private val _events = MutableSharedFlow<SettingsEvent>(extraBufferCapacity = 4)
    val events: SharedFlow<SettingsEvent> = _events.asSharedFlow()

    private var initialisedFor: String? = null

    init {
        viewModelScope.launch {
            // Best effort: without the links the "Über" section simply has fewer rows.
            try {
                val info = client.instanceInfo()
                _state.update { it.copy(privacyUrl = info.privacyUrl, imprintUrl = info.imprintUrl) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // Offline or an older server.
            }
        }
        viewModelScope.launch { themeStore.theme.collect { theme -> _state.update { it.copy(theme = theme) } } }
    }

    /** Called with the current user; re-syncs the email field when the server copy changes. */
    fun syncUser(user: User) {
        val email = user.email.orEmpty()
        if (initialisedFor != user.id || _state.value.savedEmail != email) {
            initialisedFor = user.id
            _state.update { it.copy(email = email, savedEmail = email) }
        }
    }

    fun setTheme(theme: AppTheme) = themeStore.setTheme(theme)

    fun setEmail(email: String) = _state.update { it.copy(email = email) }

    fun consumeMessage() = _state.update { it.copy(message = null) }

    fun saveEmail() {
        val current = _state.value
        if (!current.emailDirty || !current.emailLooksValid || current.isSavingEmail) return
        viewModelScope.launch {
            _state.update { it.copy(isSavingEmail = true) }
            try {
                val response = client.updateEmail(current.email.trim())
                if (response.sessionRevoked) {
                    // Every session is gone server-side; drop ours and return to login.
                    client.forceSignOut()
                    return@launch
                }
                _events.emit(SettingsEvent.UserUpdated(response.user))
                // The address changes only once the link mailed to the new address is opened.
                _state.update {
                    it.copy(
                        isSavingEmail = false,
                        message = response.message ?: "Bestätigungslink an die neue Adresse gesendet.",
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isSavingEmail = false,
                        message = e.userMessage("E-Mail konnte nicht gespeichert werden"),
                    )
                }
            }
        }
    }

    /** Downloads the member's data; the screen then asks where to save it. */
    fun exportMyData() {
        if (_state.value.isExporting) return
        viewModelScope.launch {
            _state.update { it.copy(isExporting = true) }
            try {
                val json = client.exportMyData()
                _state.update { it.copy(isExporting = false, exportJson = json) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update {
                    it.copy(isExporting = false, message = e.userMessage("Export fehlgeschlagen"))
                }
            }
        }
    }

    /** The save dialog closed (or the write finished): the data leaves memory. */
    fun exportFinished(message: String?) = _state.update { it.copy(exportJson = null, message = message ?: it.message) }

    /** Only a successful server answer removes the local account; a failure changes nothing. */
    fun deleteAccount() {
        if (_state.value.isDeletingAccount) return
        viewModelScope.launch {
            _state.update { it.copy(isDeletingAccount = true) }
            try {
                client.deleteAccount()
                _state.update { it.copy(isDeletingAccount = false) }
                _events.emit(SettingsEvent.AccountDeleted)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isDeletingAccount = false,
                        message = e.userMessage("Konto konnte nicht gelöscht werden"),
                    )
                }
            }
        }
    }

    fun sendTestPush() {
        if (_state.value.isSendingTest) return
        viewModelScope.launch {
            _state.update { it.copy(isSendingTest = true) }
            try {
                val result = client.sendTestPush()
                val devices = if (result.deviceCount == 1) "Gerät" else "Geräten"
                _state.update {
                    it.copy(
                        isSendingTest = false,
                        message =
                            "Testbenachrichtigung an ${result.sentCount} von ${result.deviceCount} " +
                                "$devices gesendet.",
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isSendingTest = false,
                        message = e.userMessage("Testbenachrichtigung konnte nicht gesendet werden"),
                    )
                }
            }
        }
    }

    /** Bytes come from the screen's photo picker; the ViewModel never touches a `Uri` or `Context`. */
    fun uploadAvatar(
        bytes: ByteArray,
        mimeType: String,
    ) {
        viewModelScope.launch {
            _state.update { it.copy(isUploadingAvatar = true) }
            try {
                val user = client.uploadAvatar(bytes, mimeType)
                _events.emit(SettingsEvent.UserUpdated(user))
                _events.emit(SettingsEvent.AvatarChanged)
                _state.update { it.copy(isUploadingAvatar = false) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update { it.copy(isUploadingAvatar = false, message = e.userMessage("Upload fehlgeschlagen")) }
            }
        }
    }

    fun removeAvatar() {
        viewModelScope.launch {
            try {
                client.deleteAvatar()
                _events.emit(SettingsEvent.UserUpdated(client.me()))
                _events.emit(SettingsEvent.AvatarChanged)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update { it.copy(message = e.userMessage("Profilbild konnte nicht entfernt werden")) }
            }
        }
    }
}
