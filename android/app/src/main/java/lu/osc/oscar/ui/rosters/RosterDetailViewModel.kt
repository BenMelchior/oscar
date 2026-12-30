package lu.osc.oscar.ui.rosters

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.model.RosterShift
import lu.osc.oscar.data.model.RosterUnit
import lu.osc.oscar.data.model.UnitRoster
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.RosterWeek
import lu.osc.oscar.domain.loadable
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

data class RosterDetailUiState(
    val roster: Loadable<UnitRoster> = Loadable.Loading,
    val weekStart: LocalDate = RosterWeek.mondayOf(LocalDate.now()),
    val selectedDay: LocalDate = LocalDate.now(),
    val isRefreshing: Boolean = false,
    /** True until the current shift has been scrolled into view once. */
    val scrollToCurrentPending: Boolean = false,
    /** Today when the screen opened — page `RosterWeek.PAGER_SPAN_DAYS` of the day pager. */
    val pagerAnchor: LocalDate = LocalDate.now(),
    /**
     * Rosters of the same organisation, this one included, for the title switcher. Empty when
     * the unit has no organisation or the list could not be loaded.
     */
    val siblings: List<RosterUnit> = emptyList(),
) {
    /** Previous week has at least one day inside the pager. */
    val canGoToPreviousWeek: Boolean get() = RosterWeek.isInPager(weekStart.minusDays(1), pagerAnchor)

    /** Next week has at least one day inside the pager. */
    val canGoToNextWeek: Boolean get() = RosterWeek.isInPager(weekStart.plusDays(7), pagerAnchor)
}

/** `RosterDetailScreen.tsx`: Monday-start week, prev/next/today, day chips, current shift highlighted. */
class RosterDetailViewModel(
    private val client: ApiClient,
) : ViewModel() {
    private val _state = MutableStateFlow(RosterDetailUiState())
    val state: StateFlow<RosterDetailUiState> = _state.asStateFlow()

    private var unitId: String? = null
    private var initialDay: LocalDate? = null

    /** [initialDay] is the day carried over from the roster switcher; null from the list or a link. */
    fun start(
        unitId: String,
        focusOnCurrent: Boolean,
        initialDay: LocalDate? = null,
    ) {
        if (this.unitId == unitId) return
        this.unitId = unitId
        this.initialDay = initialDay
        viewModelScope.launch {
            load(focusOnCurrent)
            loadSiblings()
        }
    }

    fun retry() {
        _state.update { it.copy(roster = Loadable.Loading) }
        viewModelScope.launch {
            load(focusOnCurrent = true)
            loadSiblings()
        }
    }

    fun refresh() {
        viewModelScope.launch {
            _state.update { it.copy(isRefreshing = true) }
            try {
                load(focusOnCurrent = false)
                loadSiblings()
            } finally {
                _state.update { it.copy(isRefreshing = false) }
            }
        }
    }

    fun selectDay(day: LocalDate) {
        _state.update { it.withSelectedDay(day) }
    }

    fun selectPage(page: Int) {
        _state.update { it.withSelectedDay(RosterWeek.dayForPage(page, it.pagerAnchor)) }
    }

    fun previousWeek() = shiftWeek(-7)

    fun nextWeek() = shiftWeek(7)

    fun today() {
        _state.update { it.withSelectedDay(LocalDate.now()) }
    }

    fun scrolledToCurrent() {
        _state.update { it.copy(scrollToCurrentPending = false) }
    }

    private fun shiftWeek(days: Long) {
        val weekStart = _state.value.weekStart.plusDays(days)
        val today = LocalDate.now()
        val selected = if (RosterWeek.weekDates(weekStart).contains(today)) today else weekStart
        _state.update { it.withSelectedDay(selected) }
    }

    private suspend fun load(focusOnCurrent: Boolean) {
        val id = unitId ?: return
        val result = loadable("Dienstplan konnte nicht geladen werden") { client.unitRoster(id) }
        _state.update { state ->
            val next = state.copy(roster = result)
            if (focusOnCurrent && result is Loadable.Success) {
                next.withFocus(result.data.shifts, initialDay)
            } else {
                next
            }
        }
    }

    /** After the roster is on screen, so a failing list never holds it up. */
    private suspend fun loadSiblings() {
        val entityName = (_state.value.roster as? Loadable.Success)?.data?.unit?.entityName ?: return
        val units =
            try {
                client.units()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                return
            }
        _state.update { it.copy(siblings = units.filter { unit -> unit.entityName == entityName }) }
    }
}

/**
 * Jump to the current shift's day, otherwise today. A day carried over from the switcher wins,
 * unless it is the running shift's day — then that shift is focused and scrolled to as usual.
 */
internal fun RosterDetailUiState.withFocus(
    shifts: List<RosterShift>,
    initialDay: LocalDate?,
    at: Instant = Instant.now(),
    zone: ZoneId = ZoneId.systemDefault(),
): RosterDetailUiState {
    val current = RosterWeek.findCurrentShift(shifts, at)
    val focusDay = current?.let { RosterWeek.focusDayForShift(it, at, zone) } ?: at.atZone(zone).toLocalDate()
    if (initialDay != null && initialDay != focusDay) {
        return withSelectedDay(initialDay).copy(scrollToCurrentPending = false)
    }
    return withSelectedDay(focusDay).copy(scrollToCurrentPending = current != null)
}

/** Clamped into the pager; the week card always follows the selected day. */
internal fun RosterDetailUiState.withSelectedDay(day: LocalDate): RosterDetailUiState {
    val clamped = RosterWeek.clampToPager(day, pagerAnchor)
    return copy(weekStart = RosterWeek.mondayOf(clamped), selectedDay = clamped)
}
