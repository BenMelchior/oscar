package lu.osc.oscar.ui.overview

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.AlarmResponseRoundsStore
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.ApiException
import lu.osc.oscar.data.model.InterventionStats
import lu.osc.oscar.data.model.InterventionStatsByUnitResponse
import lu.osc.oscar.data.model.OpenSurveyItem
import lu.osc.oscar.data.model.OverviewCalendarsPayload
import lu.osc.oscar.data.model.PendingAlarmResponse
import lu.osc.oscar.data.model.RecentInterventionItem
import lu.osc.oscar.data.model.RosterUnit
import lu.osc.oscar.data.model.ShiftListItem
import lu.osc.oscar.data.model.UnitRoster
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.OverviewDashboard
import lu.osc.oscar.domain.loadable
import lu.osc.oscar.domain.userMessage

data class OverviewUiState(
    /** Open feedback rounds (answered or not) for the pinned box; not a configurable widget. */
    val openRounds: List<PendingAlarmResponse> = emptyList(),
    /** Round whose answer is being changed from the box. */
    val roundPendingId: String? = null,
    val roundError: String? = null,
    val currentShift: Loadable<ShiftListItem?> = Loadable.Loading,
    val units: Loadable<List<RosterUnit>> = Loadable.Loading,
    val expandedUnits: Set<String> = emptySet(),
    val unitRosters: Map<String, Loadable<UnitRoster>> = emptyMap(),
    val stats: Loadable<InterventionStats> = Loadable.Loading,
    val recent: Loadable<List<RecentInterventionItem>> = Loadable.Loading,
    val calendars: Loadable<OverviewCalendarsPayload> = Loadable.Loading,
    val openSurveys: Loadable<List<OpenSurveyItem>> = Loadable.Loading,
    /** Survey currently being answered from the widget. */
    val surveyPendingId: String? = null,
    val surveyError: String? = null,
    val isRefreshing: Boolean = false,
    /** `today` | `week` | `month` while the by-unit sheet is open. */
    val statsPeriod: String? = null,
    val statsByUnit: Loadable<InterventionStatsByUnitResponse> = Loadable.Loading,
) {
    /**
     * Current shift, calendar and open surveys stay hidden while loading and when there is
     * nothing to show; a failed load still shows its error.
     */
    fun isWidgetEmpty(id: String): Boolean =
        when (id) {
            OverviewDashboard.CURRENT_SHIFT -> {
                currentShift !is Loadable.Error && currentShift.dataOrNull == null
            }

            OverviewDashboard.CALENDAR -> {
                val feeds = calendars.dataOrNull?.calendars.orEmpty()
                calendars !is Loadable.Error && feeds.all { it.events.isEmpty() }
            }

            OverviewDashboard.ACTIVITY_SURVEYS -> {
                openSurveys !is Loadable.Error && openSurveys.dataOrNull.isNullOrEmpty()
            }

            else -> {
                false
            }
        }
}

/** Overview dashboard: widgets load independently so one failing card never blanks the page. */
class OverviewViewModel(
    private val client: ApiClient,
    private val alarmResponseRounds: AlarmResponseRoundsStore,
) : ViewModel() {
    private val _state = MutableStateFlow(OverviewUiState())
    val state: StateFlow<OverviewUiState> = _state.asStateFlow()

    private var started = false
    private var refreshJob: Job? = null

    init {
        // Shared with the overlay: an answer given there shows here at once, and vice versa.
        viewModelScope.launch {
            var answers: Map<String, String?>? = null
            alarmResponseRounds.rounds.collect { rounds ->
                _state.update { it.copy(openRounds = rounds) }
                // A changed own answer flips `canViewDetails` on the recent rows ("coming" links
                // them, "not coming" unlinks them), so they reload now instead of on the next poll.
                val next = rounds.associate { it.alarmId to it.myAnswer }
                val changed = answers != null && next.any { (id, answer) -> answers?.get(id) != answer }
                answers = next
                if (changed && _state.value.recent !is Loadable.Loading) reloadRecent()
            }
        }
    }

    private suspend fun reloadRecent() {
        val recent = loadable("Letzte Einsätze konnten nicht geladen werden") { client.recentInterventions() }
        _state.update { it.copy(recent = recent) }
    }

    /** Changes the own answer from the pinned box (PUT), then reloads the rounds for the counts. */
    fun respondToRound(
        alarmId: String,
        answer: String,
    ) {
        if (_state.value.roundPendingId != null) return
        viewModelScope.launch {
            _state.update { it.copy(roundPendingId = alarmId, roundError = null) }
            try {
                alarmResponseRounds.submit(alarmId, answer)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                val message =
                    if (e is ApiException && e.status == HTTP_CONFLICT) {
                        "Die Rückmeldefrist ist abgelaufen"
                    } else {
                        e.userMessage("Rückmeldung konnte nicht gespeichert werden")
                    }
                _state.update { it.copy(roundError = message) }
            } finally {
                _state.update { it.copy(roundPendingId = null) }
            }
            alarmResponseRounds.refresh()
        }
    }

    fun start(
        canReadAlarms: Boolean,
        canReadCalendars: Boolean,
        showsSurveys: Boolean = true,
    ) {
        if (started) return
        started = true
        viewModelScope.launch { loadStatic() }
        viewModelScope.launch { loadLive(canReadAlarms, canReadCalendars, showsSurveys) }
    }

    /** The 60 s poll: stats, recent interventions, calendars, open surveys and feedback rounds. */
    fun refreshLive(
        canReadAlarms: Boolean,
        canReadCalendars: Boolean,
        showsSurveys: Boolean = true,
    ) {
        viewModelScope.launch { loadLive(canReadAlarms, canReadCalendars, showsSurveys) }
    }

    /** Back from the survey screen: an answer given there must show up now, not on the next tick. */
    fun refreshSurveysIfStarted(showsSurveys: Boolean) {
        if (!started || !showsSurveys) return
        viewModelScope.launch { reloadSurveys() }
    }

    /** A failed refresh keeps the last loaded list on screen (SPEC.md behaviour 12). */
    private suspend fun reloadSurveys() {
        val surveys = loadable("Umfragen konnten nicht geladen werden") { client.openActivitySurveys() }
        _state.update { it.copy(openSurveys = keepLoaded(it.openSurveys, surveys)) }
    }

    /** Inline Anmelden / Abmelden in the widget; reloads the list afterwards. */
    fun respondToSurvey(
        activityId: String,
        answer: String,
    ) {
        if (_state.value.surveyPendingId != null) return
        viewModelScope.launch {
            _state.update { it.copy(surveyPendingId = activityId, surveyError = null) }
            try {
                client.respondToActivitySurvey(activityId, answer)
                reloadSurveys()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update { it.copy(surveyError = e.userMessage("Antwort konnte nicht gespeichert werden")) }
            } finally {
                _state.update { it.copy(surveyPendingId = null) }
            }
        }
    }

    /** Pull-to-refresh: everything, including expanded unit rosters. */
    fun refreshAll(
        canReadAlarms: Boolean,
        canReadCalendars: Boolean,
        showsSurveys: Boolean = true,
    ) {
        if (refreshJob?.isActive == true) return
        refreshJob =
            viewModelScope.launch {
                _state.update { it.copy(isRefreshing = true) }
                try {
                    coroutineScope {
                        val a = async { loadStatic() }
                        val b = async { loadLive(canReadAlarms, canReadCalendars, showsSurveys) }
                        val expanded = _state.value.expandedUnits.toList()
                        val rosters = expanded.map { id -> async { loadUnitRoster(id) } }
                        a.await()
                        b.await()
                        rosters.forEach { it.await() }
                    }
                } finally {
                    _state.update { it.copy(isRefreshing = false) }
                }
            }
    }

    private var seededRostersExpanded: Boolean? = null

    /** Set while "expand every row" waits for the units to load; picks the rows the card shows. */
    private var pendingExpandAll: ((RosterUnit) -> Boolean)? = null

    /**
     * The setting only picks the starting state; a tap still toggles a row for this visit. Only a
     * changed preference overrides the rows, so a collapse survives returning to the overview.
     */
    fun seedRostersExpanded(
        expanded: Boolean,
        shownUnit: (RosterUnit) -> Boolean,
    ) {
        if (seededRostersExpanded == expanded) return
        seededRostersExpanded = expanded
        if (expanded) {
            pendingExpandAll = shownUnit
            expandAllIfPending()
        } else {
            pendingExpandAll = null
            _state.update { it.copy(expandedUnits = emptySet()) }
        }
    }

    /** Expands every row of the Dienstpläne card and loads their shifts, once the units are in. */
    private fun expandAllIfPending() {
        val shownUnit = pendingExpandAll ?: return
        val all = (_state.value.units as? Loadable.Success)?.data ?: return
        pendingExpandAll = null
        val ids = all.filter(shownUnit).map { it.id }
        _state.update { it.copy(expandedUnits = ids.toSet()) }
        ids.filter { _state.value.unitRosters[it] !is Loadable.Success }.forEach { id ->
            viewModelScope.launch { loadUnitRoster(id) }
        }
    }

    /** Roster rows expand and lazily load the unit roster once. */
    fun toggleUnit(unitId: String) {
        val expanded = unitId in _state.value.expandedUnits
        _state.update {
            it.copy(expandedUnits = if (expanded) it.expandedUnits - unitId else it.expandedUnits + unitId)
        }
        if (!expanded && _state.value.unitRosters[unitId] !is Loadable.Success) {
            viewModelScope.launch { loadUnitRoster(unitId) }
        }
    }

    fun retryUnit(unitId: String) {
        viewModelScope.launch { loadUnitRoster(unitId) }
    }

    fun openStats(period: String) {
        _state.update { it.copy(statsPeriod = period, statsByUnit = Loadable.Loading) }
        viewModelScope.launch {
            val result = loadable("Statistik konnte nicht geladen werden") { client.interventionStatsByUnit(period) }
            _state.update { if (it.statsPeriod == period) it.copy(statsByUnit = result) else it }
        }
    }

    fun closeStats() {
        _state.update { it.copy(statsPeriod = null) }
    }

    private suspend fun loadStatic() =
        coroutineScope {
            val shift =
                async {
                    loadable<ShiftListItem?>(
                        "Aktuelle Schicht konnte nicht geladen werden",
                    ) { client.myCurrentShift() }
                }
            val units = async { loadable("Dienstpläne konnten nicht geladen werden") { client.units() } }
            val shiftResult = shift.await()
            val unitsResult = units.await()
            _state.update { it.copy(currentShift = shiftResult, units = unitsResult) }
            expandAllIfPending()
        }

    private suspend fun loadLive(
        canReadAlarms: Boolean,
        canReadCalendars: Boolean,
        showsSurveys: Boolean,
    ) = coroutineScope {
        // Not permission-gated: the backend only lists rounds of the caller's alarm groups.
        val rounds = async { alarmResponseRounds.refresh() }
        val stats =
            if (canReadAlarms) {
                async {
                    loadable("Statistik konnte nicht geladen werden") { client.interventionStats() }
                }
            } else {
                null
            }
        val recent =
            if (canReadAlarms) {
                async { loadable("Letzte Einsätze konnten nicht geladen werden") { client.recentInterventions() } }
            } else {
                null
            }
        val calendars =
            if (canReadCalendars) {
                async { loadable("Kalender konnte nicht geladen werden") { client.overviewCalendars() } }
            } else {
                null
            }
        val surveys =
            if (showsSurveys) {
                async { loadable("Umfragen konnten nicht geladen werden") { client.openActivitySurveys() } }
            } else {
                null
            }
        val statsResult = stats?.await()
        val recentResult = recent?.await()
        val calendarsResult = calendars?.await()
        val surveysResult = surveys?.await()
        rounds.await()
        _state.update {
            it.copy(
                stats = statsResult ?: it.stats,
                recent = recentResult ?: it.recent,
                calendars = calendarsResult ?: it.calendars,
                openSurveys = surveysResult?.let { next -> keepLoaded(it.openSurveys, next) } ?: it.openSurveys,
            )
        }
    }

    private fun <T> keepLoaded(
        current: Loadable<T>,
        next: Loadable<T>,
    ): Loadable<T> = if (next is Loadable.Error && current is Loadable.Success) current else next

    private suspend fun loadUnitRoster(unitId: String) {
        _state.update { it.copy(unitRosters = it.unitRosters + (unitId to Loadable.Loading)) }
        val result = loadable("Dienstplan konnte nicht geladen werden") { client.unitRoster(unitId) }
        _state.update { it.copy(unitRosters = it.unitRosters + (unitId to result)) }
    }

    private companion object {
        const val HTTP_CONFLICT = 409
    }
}
