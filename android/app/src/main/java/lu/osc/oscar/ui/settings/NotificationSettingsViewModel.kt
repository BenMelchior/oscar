package lu.osc.oscar.ui.settings

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.model.InterventionNotificationSettings
import lu.osc.oscar.data.model.PatchSubscription
import lu.osc.oscar.data.model.UnitSubscription
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.loadable
import lu.osc.oscar.domain.userMessage

data class NotificationSettingsUiState(
    val settings: Loadable<InterventionNotificationSettings> = Loadable.Loading,
    val subscriptions: List<UnitSubscription> = emptyList(),
    /** Snapshot the dirty check compares against. */
    val saved: List<UnitSubscription> = emptyList(),
    val isSaving: Boolean = false,
    val isRefreshing: Boolean = false,
    val message: String? = null,
) {
    val dirty: Boolean get() = subscriptions != saved
}

/** `NotificationSettingsScreen.tsx`: per-unit Push / Frontend, PUT replaces the whole state. */
class NotificationSettingsViewModel(
    private val client: ApiClient,
) : ViewModel() {
    private val _state = MutableStateFlow(NotificationSettingsUiState())
    val state: StateFlow<NotificationSettingsUiState> = _state.asStateFlow()

    private var started = false

    fun start() {
        if (started) return
        started = true
        viewModelScope.launch { load() }
    }

    fun retry() {
        _state.update { it.copy(settings = Loadable.Loading) }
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

    fun setPush(
        unitId: String,
        enabled: Boolean,
    ) = patch(unitId) { it.copy(pushEnabled = enabled) }

    fun setFrontend(
        unitId: String,
        enabled: Boolean,
    ) = patch(unitId) { it.copy(frontendEnabled = enabled) }

    private fun patch(
        unitId: String,
        transform: (UnitSubscription) -> UnitSubscription,
    ) {
        _state.update { state ->
            state.copy(
                subscriptions =
                    state.subscriptions.map {
                        if (it.unitId ==
                            unitId
                        ) {
                            transform(it)
                        } else {
                            it
                        }
                    },
            )
        }
    }

    fun save() {
        val current = _state.value
        if (!current.dirty || current.isSaving) return
        viewModelScope.launch {
            _state.update { it.copy(isSaving = true) }
            try {
                val result =
                    client.updateInterventionNotificationSettings(
                        current.subscriptions.map {
                            PatchSubscription(
                                it.unitId,
                                it.pushEnabled,
                                it.frontendEnabled,
                            )
                        },
                    )
                _state.update {
                    it.copy(
                        settings = Loadable.Success(result),
                        subscriptions = result.units,
                        saved = result.units,
                        isSaving = false,
                        message = "Benachrichtigungseinstellungen wurden aktualisiert.",
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isSaving = false,
                        message = e.userMessage("Einstellungen konnten nicht gespeichert werden"),
                    )
                }
            }
        }
    }

    private suspend fun load() {
        val result =
            loadable("Einstellungen konnten nicht geladen werden") { client.interventionNotificationSettings() }
        _state.update { state ->
            val units = (result as? Loadable.Success)?.data?.units
            state.copy(
                settings = result,
                subscriptions = units ?: state.subscriptions,
                saved = units ?: state.saved,
            )
        }
    }
}
