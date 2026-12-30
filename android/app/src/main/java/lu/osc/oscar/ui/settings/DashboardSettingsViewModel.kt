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
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.model.OverviewDashboardWidget
import lu.osc.oscar.data.model.PatchUserPreferencesRequest
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.OverviewDashboard
import lu.osc.oscar.domain.userMessage

data class DashboardSettingsUiState(
    val widgets: List<OverviewDashboardWidget> = OverviewDashboard.defaultWidgets(),
    val calendarMode: String = "days",
    val calendarDays: String = "7",
    val calendarEvents: String = "20",
    val recentHours: String = OverviewDashboard.DEFAULT_RECENT_INTERVENTIONS_HOURS.toString(),
    val rostersExpanded: Boolean = false,
    val isSavingRostersExpanded: Boolean = false,
    val isSavingWidgets: Boolean = false,
    val isSavingCalendar: Boolean = false,
    val isSavingHours: Boolean = false,
    val message: String? = null,
    private val savedMode: String = "days",
    private val savedDays: Int = 7,
    private val savedEvents: Int = 20,
    private val savedHours: Int = OverviewDashboard.DEFAULT_RECENT_INTERVENTIONS_HOURS,
) {
    val calendarDirty: Boolean
        get() =
            calendarMode != savedMode || clampDays(calendarDays) != savedDays ||
                clampEvents(calendarEvents) != savedEvents
    val recentHoursDirty: Boolean get() = clampRecentHours(recentHours) != savedHours

    /** After a hours save: take the stored value, keep unsaved calendar edits. */
    fun withSavedHours(user: User): DashboardSettingsUiState =
        copy(
            recentHours = user.recentInterventionsHours.toString(),
            savedHours = user.recentInterventionsHours,
            isSavingHours = false,
        )

    /** After a calendar save: take the stored values, keep unsaved hours edits. */
    fun withSavedCalendar(user: User): DashboardSettingsUiState =
        copy(
            calendarMode = user.overviewCalendarWindowMode,
            calendarDays = user.overviewCalendarWindowDays.toString(),
            calendarEvents = user.overviewCalendarWindowEvents.toString(),
            savedMode = user.overviewCalendarWindowMode,
            savedDays = user.overviewCalendarWindowDays,
            savedEvents = user.overviewCalendarWindowEvents,
            isSavingCalendar = false,
        )

    companion object {
        fun clampDays(raw: String): Int = (raw.trim().toIntOrNull() ?: 7).coerceIn(1, 30)

        fun clampEvents(raw: String): Int = (raw.trim().toIntOrNull() ?: 20).coerceIn(1, 100)

        fun clampRecentHours(raw: String): Int =
            (raw.trim().toIntOrNull() ?: OverviewDashboard.DEFAULT_RECENT_INTERVENTIONS_HOURS)
                .coerceIn(
                    OverviewDashboard.RECENT_INTERVENTIONS_HOURS_MIN,
                    OverviewDashboard.RECENT_INTERVENTIONS_HOURS_MAX,
                )

        fun fromUser(user: User): DashboardSettingsUiState =
            DashboardSettingsUiState(
                widgets = OverviewDashboard.parse(user.overviewDashboardWidgets),
                calendarMode = user.overviewCalendarWindowMode,
                calendarDays = user.overviewCalendarWindowDays.toString(),
                calendarEvents = user.overviewCalendarWindowEvents.toString(),
                recentHours = user.recentInterventionsHours.toString(),
                rostersExpanded = user.overviewRostersExpanded,
                savedMode = user.overviewCalendarWindowMode,
                savedDays = user.overviewCalendarWindowDays,
                savedEvents = user.overviewCalendarWindowEvents,
                savedHours = user.recentInterventionsHours,
            )
    }
}

/** `DashboardSettingsScreen.tsx`: toggles and order persist immediately; hours and calendar behind "Speichern". */
class DashboardSettingsViewModel(
    private val client: ApiClient,
) : ViewModel() {
    private val widgetMutex = Mutex()
    private var widgetGeneration = 0

    private val _state = MutableStateFlow(DashboardSettingsUiState())
    val state: StateFlow<DashboardSettingsUiState> = _state.asStateFlow()

    private val _userUpdates = MutableSharedFlow<User>(extraBufferCapacity = 4)
    val userUpdates: SharedFlow<User> = _userUpdates.asSharedFlow()

    private var initialised = false

    fun syncUser(user: User) {
        if (initialised) return
        initialised = true
        _state.value = DashboardSettingsUiState.fromUser(user)
    }

    fun consumeMessage() = _state.update { it.copy(message = null) }

    fun setVisible(
        id: String,
        visible: Boolean,
    ) = persistWidgets(OverviewDashboard.setVisible(_state.value.widgets, id, visible))

    fun move(
        fromIndex: Int,
        toIndex: Int,
    ) = persistWidgets(OverviewDashboard.move(_state.value.widgets, fromIndex, toIndex))

    fun setCalendarMode(mode: String) = _state.update { it.copy(calendarMode = mode) }

    fun setCalendarDays(value: String) = _state.update { it.copy(calendarDays = value.filter(Char::isDigit).take(3)) }

    fun setCalendarEvents(value: String) =
        _state.update { it.copy(calendarEvents = value.filter(Char::isDigit).take(3)) }

    fun setRecentHours(value: String) = _state.update { it.copy(recentHours = value.filter(Char::isDigit).take(2)) }

    /**
     * Rapid toggles and moves are serialised: each PATCH waits for the previous one, and a
     * change that was superseded before its turn is skipped. The server therefore always ends
     * on the newest list, and an older answer never overwrites the newer local order.
     */
    private fun persistWidgets(next: List<OverviewDashboardWidget>) {
        if (next == _state.value.widgets) return
        val generation = ++widgetGeneration
        _state.update { it.copy(widgets = next, isSavingWidgets = true) }
        viewModelScope.launch {
            widgetMutex.withLock {
                if (generation != widgetGeneration) return@withLock
                try {
                    val user = client.patchPreferences(PatchUserPreferencesRequest(overviewDashboardWidgets = next))
                    if (generation == widgetGeneration) {
                        _userUpdates.emit(user)
                        _state.update { it.copy(isSavingWidgets = false) }
                    }
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    _state.update {
                        it.copy(
                            isSavingWidgets = false,
                            message = e.userMessage("Einstellungen konnten nicht gespeichert werden"),
                        )
                    }
                }
            }
        }
    }

    /** A switch, so it saves on change; a failed save flips it back. */
    fun setRostersExpanded(expanded: Boolean) {
        val previous = _state.value.rostersExpanded
        if (expanded == previous) return
        _state.update { it.copy(rostersExpanded = expanded, isSavingRostersExpanded = true) }
        viewModelScope.launch {
            try {
                val user = client.patchPreferences(PatchUserPreferencesRequest(overviewRostersExpanded = expanded))
                _userUpdates.emit(user)
                _state.update {
                    it.copy(rostersExpanded = user.overviewRostersExpanded, isSavingRostersExpanded = false)
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        rostersExpanded = previous,
                        isSavingRostersExpanded = false,
                        message = e.userMessage("Einstellungen konnten nicht gespeichert werden"),
                    )
                }
            }
        }
    }

    fun saveRecentHours() {
        val hours = DashboardSettingsUiState.clampRecentHours(_state.value.recentHours)
        viewModelScope.launch {
            _state.update { it.copy(isSavingHours = true) }
            try {
                val user = client.patchPreferences(PatchUserPreferencesRequest(recentInterventionsHours = hours))
                _userUpdates.emit(user)
                _state.update {
                    it.withSavedHours(user).copy(message = "Einstellungen für letzte Einsätze gespeichert.")
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isSavingHours = false,
                        message = e.userMessage("Einstellungen konnten nicht gespeichert werden"),
                    )
                }
            }
        }
    }

    fun saveCalendar() {
        val current = _state.value
        viewModelScope.launch {
            _state.update { it.copy(isSavingCalendar = true) }
            try {
                val user =
                    client.patchPreferences(
                        PatchUserPreferencesRequest(
                            overviewCalendarWindowMode = current.calendarMode,
                            overviewCalendarWindowDays = DashboardSettingsUiState.clampDays(current.calendarDays),
                            overviewCalendarWindowEvents = DashboardSettingsUiState.clampEvents(current.calendarEvents),
                        ),
                    )
                _userUpdates.emit(user)
                _state.update { it.withSavedCalendar(user).copy(message = "Kalender-Einstellungen gespeichert.") }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isSavingCalendar = false,
                        message = e.userMessage("Kalender-Einstellungen konnten nicht gespeichert werden"),
                    )
                }
            }
        }
    }
}
