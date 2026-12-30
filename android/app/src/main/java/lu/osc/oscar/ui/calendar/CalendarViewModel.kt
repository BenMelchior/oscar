package lu.osc.oscar.ui.calendar

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.ApiException
import lu.osc.oscar.data.model.CalendarEvent
import lu.osc.oscar.data.model.CalendarEventsResponse
import lu.osc.oscar.data.model.CalendarListItem
import lu.osc.oscar.data.model.EditScope
import lu.osc.oscar.domain.CalendarDates
import lu.osc.oscar.domain.CalendarView
import lu.osc.oscar.domain.EventDefaults
import lu.osc.oscar.domain.EventForm
import lu.osc.oscar.domain.EventFormException
import lu.osc.oscar.domain.EventFormState
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.loadable
import lu.osc.oscar.domain.userMessage
import java.time.LocalDate
import java.time.ZoneId

enum class ScopeAction { SAVE, DELETE }

/** The open editor: `event == null` creates. */
data class EditorState(
    val event: CalendarEvent?,
    val calendar: CalendarListItem?,
    val form: EventFormState,
    val readOnly: Boolean,
    val error: String? = null,
    val isSaving: Boolean = false,
    val scopePrompt: ScopeAction? = null,
    val confirmDelete: Boolean = false,
) {
    val isEdit: Boolean get() = event != null
}

data class CalendarUiState(
    val view: CalendarView = CalendarView.WEEK,
    val anchor: LocalDate = LocalDate.now(),
    val hidden: Set<String> = emptySet(),
    val events: Loadable<CalendarEventsResponse> = Loadable.Loading,
    val isRefreshing: Boolean = false,
    val filterOpen: Boolean = false,
    val editor: EditorState? = null,
    /** Transient banner, e.g. the 409 text after a conflicting save. */
    val message: String? = null,
) {
    val weekStart: LocalDate get() = CalendarDates.startOfWeek(anchor)
    val monthDays: List<LocalDate> get() = CalendarDates.monthGridDays(anchor)

    /** Loaded window `[start, end)` (SPEC.md behaviour 12). */
    val windowStart: LocalDate get() = if (view == CalendarView.WEEK) weekStart else monthDays.first()
    val windowEnd: LocalDate get() =
        if (view ==
            CalendarView.WEEK
        ) {
            weekStart.plusDays(7)
        } else {
            monthDays.first().plusDays(42)
        }

    val calendars: List<CalendarListItem> get() = events.dataOrNull?.calendars.orEmpty()
    val writableCalendars: List<CalendarListItem> get() = calendars.filter { it.canWrite }
    val canCreate: Boolean get() = writableCalendars.isNotEmpty()
    val visibleEvents: List<CalendarEvent> get() =
        events.dataOrNull
            ?.events
            .orEmpty()
            .filter { it.calendarId !in hidden }
}

/** The `/calendars` page: window loading with cancellation, local visibility filter, editor flows. */
class CalendarViewModel(
    private val client: ApiClient,
    private val zone: ZoneId = ZoneId.systemDefault(),
) : ViewModel() {
    private val _state = MutableStateFlow(CalendarUiState())
    val state: StateFlow<CalendarUiState> = _state.asStateFlow()

    private var loadJob: Job? = null
    private var started = false

    fun start() {
        if (started) return
        started = true
        reload()
    }

    fun retry() = reload(showLoading = true)

    fun refresh() {
        _state.update { it.copy(isRefreshing = true) }
        reload(showLoading = false)
    }

    fun setView(view: CalendarView) {
        if (view == _state.value.view) return
        _state.update { it.copy(view = view) }
        reload()
    }

    fun shift(direction: Int) {
        _state.update {
            val anchor =
                if (it.view ==
                    CalendarView.WEEK
                ) {
                    it.weekStart.plusWeeks(direction.toLong())
                } else {
                    it.anchor.withDayOfMonth(1).plusMonths(direction.toLong())
                }
            it.copy(anchor = anchor)
        }
        reload()
    }

    fun today() {
        _state.update { it.copy(anchor = LocalDate.now()) }
        reload()
    }

    /** "+n weitere" in the month grid switches to that day's week. */
    fun showWeekOf(day: LocalDate) {
        _state.update { it.copy(view = CalendarView.WEEK, anchor = day) }
        reload()
    }

    fun toggleCalendar(id: String) {
        _state.update { it.copy(hidden = if (id in it.hidden) it.hidden - id else it.hidden + id) }
    }

    fun setFilterOpen(open: Boolean) = _state.update { it.copy(filterOpen = open) }

    fun consumeMessage() = _state.update { it.copy(message = null) }

    /** Switching view or period cancels the running load; a stale response is never applied. */
    private fun reload(showLoading: Boolean = true) {
        loadJob?.cancel()
        val snapshot = _state.value
        if (showLoading) _state.update { it.copy(events = Loadable.Loading) }
        loadJob =
            viewModelScope.launch {
                val from = Formatters.iso(snapshot.windowStart.atStartOfDay(zone).toInstant())
                val to = Formatters.iso(snapshot.windowEnd.atStartOfDay(zone).toInstant())
                val result = loadable("Termine konnten nicht geladen werden") { client.calendarEvents(from, to) }
                _state.update { it.copy(events = result, isRefreshing = false) }
            }
    }

    // ---- editor -----------------------------------------------------------

    fun openCreate(defaults: EventDefaults) {
        val current = _state.value
        if (!current.canCreate) return
        val form = EventForm.initial(null, current.writableCalendars, defaults, zone)
        _state.update {
            it.copy(
                editor =
                    EditorState(
                        event = null,
                        calendar = current.writableCalendars.firstOrNull(),
                        form = form,
                        readOnly = false,
                    ),
            )
        }
    }

    /** Toolbar "+": today when inside the window, else the window start, 09:00–10:00. */
    fun openCreateDefault() {
        val current = _state.value
        val today = LocalDate.now()
        val day =
            if (!today.isBefore(current.windowStart) &&
                today.isBefore(current.windowEnd)
            ) {
                today
            } else {
                current.windowStart
            }
        openCreate(timedSlot(day))
    }

    fun openCreateAllDay(day: LocalDate) {
        val start = day.atStartOfDay(zone)
        openCreate(EventDefaults(start, start.plusDays(1), allDay = true))
    }

    fun openCreateTimed(day: LocalDate) = openCreate(timedSlot(day))

    private fun timedSlot(day: LocalDate): EventDefaults {
        val start = day.atTime(9, 0).atZone(zone)
        return EventDefaults(start, day.atTime(10, 0).atZone(zone), allDay = false)
    }

    fun openEdit(event: CalendarEvent) {
        val current = _state.value
        val calendar = current.calendars.firstOrNull { it.id == event.calendarId }
        val readOnly = !(calendar?.canWrite ?: false)
        val defaults = timedSlot(LocalDate.now())
        val form = EventForm.initial(event, current.writableCalendars, defaults, zone)
        _state.update {
            it.copy(
                editor = EditorState(event = event, calendar = calendar, form = form, readOnly = readOnly),
            )
        }
    }

    fun closeEditor() = _state.update { it.copy(editor = null) }

    fun updateForm(transform: (EventFormState) -> EventFormState) {
        _state.update { state ->
            val editor = state.editor ?: return@update state
            state.copy(editor = editor.copy(form = transform(editor.form), error = null))
        }
    }

    fun toggleAllDay(allDay: Boolean) = updateForm { EventForm.toggleAllDay(it, allDay) }

    fun selectCalendar(id: String) {
        _state.update { state ->
            val editor = state.editor ?: return@update state
            state.copy(
                editor =
                    editor.copy(
                        form = editor.form.copy(calendarId = id),
                        calendar =
                            state.calendars.firstOrNull {
                                it.id ==
                                    id
                            },
                    ),
            )
        }
    }

    /** Save: recurring occurrences ask for a scope; everything else goes straight out with `all`. */
    fun requestSave() {
        val editor = _state.value.editor ?: return
        if (editor.readOnly) return
        if (editor.isEdit && editor.event?.isRecurring == true) {
            _state.update { it.copy(editor = editor.copy(scopePrompt = ScopeAction.SAVE)) }
        } else {
            save(EditScope.ALL)
        }
    }

    fun requestDelete() {
        val editor = _state.value.editor ?: return
        val event = editor.event ?: return
        if (event.isRecurring) {
            _state.update { it.copy(editor = editor.copy(scopePrompt = ScopeAction.DELETE)) }
        } else {
            _state.update { it.copy(editor = editor.copy(confirmDelete = true)) }
        }
    }

    fun cancelPrompt() =
        _state.update { state -> state.copy(editor = state.editor?.copy(scopePrompt = null, confirmDelete = false)) }

    fun chooseScope(scope: EditScope) {
        val editor = _state.value.editor ?: return
        val action = editor.scopePrompt ?: return
        _state.update { it.copy(editor = editor.copy(scopePrompt = null)) }
        if (action == ScopeAction.DELETE) delete(scope) else save(scope)
    }

    fun confirmDelete() {
        _state.update { state -> state.copy(editor = state.editor?.copy(confirmDelete = false)) }
        delete(EditScope.ALL)
    }

    private fun save(scope: EditScope) {
        val editor = _state.value.editor ?: return
        viewModelScope.launch {
            _state.update { it.copy(editor = it.editor?.copy(isSaving = true, error = null)) }
            try {
                if (editor.form.calendarId.isBlank()) throw EventFormException("Kalender wählen")
                var payload = EventForm.buildPayload(editor.form, zone)
                val event = editor.event
                if (event != null) {
                    if (event.isRecurring && event.rrule == null) {
                        // A rule the form cannot represent: `null` leaves the stored rule untouched on the server.
                        payload = payload.copy(rrule = null)
                    }
                    client.updateEvent(event.calendarId, event.uid, payload, scope, event.recurrenceId)
                } else {
                    client.createEvent(editor.form.calendarId, payload)
                }
                _state.update { it.copy(editor = null) }
                reload(showLoading = false)
            } catch (e: CancellationException) {
                throw e
            } catch (e: EventFormException) {
                _state.update { it.copy(editor = it.editor?.copy(isSaving = false, error = e.message)) }
            } catch (e: ApiException) {
                // 409: keep the editor open and reload the window so the user sees the server's version.
                _state.update { it.copy(editor = it.editor?.copy(isSaving = false, error = e.message)) }
                if (e.status == 409) reload(showLoading = false)
            } catch (e: Exception) {
                _state.update { it.copy(editor = it.editor?.copy(isSaving = false, error = e.userMessage())) }
            }
        }
    }

    private fun delete(scope: EditScope) {
        val editor = _state.value.editor ?: return
        val event = editor.event ?: return
        viewModelScope.launch {
            _state.update { it.copy(editor = it.editor?.copy(isSaving = true, error = null)) }
            try {
                client.deleteEvent(event.calendarId, event.uid, scope, event.recurrenceId)
                _state.update { it.copy(editor = null) }
                reload(showLoading = false)
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                _state.update { it.copy(editor = it.editor?.copy(isSaving = false, error = e.message)) }
                if (e.status == 409) reload(showLoading = false)
            } catch (e: Exception) {
                _state.update { it.copy(editor = it.editor?.copy(isSaving = false, error = e.userMessage())) }
            }
        }
    }
}
