package lu.osc.oscar.ui.interventions

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.model.InterventionListItem
import lu.osc.oscar.domain.InterventionGrouping
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.userMessage

data class InterventionListUiState(
    /** The first page's outcome drives the full-screen loading / error states. */
    val initial: Loadable<Unit> = Loadable.Loading,
    val items: List<InterventionListItem> = emptyList(),
    val total: Int = 0,
    val isLoadingMore: Boolean = false,
    val loadMoreError: String? = null,
    val isRefreshing: Boolean = false,
    /** "Demo-Alarm auslösen" in flight. */
    val isTriggeringDemoAlarm: Boolean = false,
    /** One-shot snackbar text after a demo alarm (success, 429 "Bitte kurz warten", 403 …). */
    val demoAlarmMessage: String? = null,
) {
    val canLoadMore: Boolean get() = InterventionGrouping.hasMore(items.size, total)
}

/** 25 per page (`InterventionGrouping.PAGE_SIZE`), de-duplicated across pages. */
class InterventionListViewModel(
    private val client: ApiClient,
) : ViewModel() {
    private val _state = MutableStateFlow(InterventionListUiState())
    val state: StateFlow<InterventionListUiState> = _state.asStateFlow()

    private var started = false

    fun start() {
        if (started) return
        started = true
        viewModelScope.launch { loadFirstPage() }
    }

    fun retry() {
        _state.update { it.copy(initial = Loadable.Loading) }
        viewModelScope.launch { loadFirstPage() }
    }

    fun refresh() {
        viewModelScope.launch {
            _state.update { it.copy(isRefreshing = true) }
            try {
                loadFirstPage()
            } finally {
                _state.update { it.copy(isRefreshing = false) }
            }
        }
    }

    /**
     * Demo servers only: fires a synthetic alarm, then reloads the first page so it shows up
     * (push is off in demo mode). Errors surface the backend's text, e.g. the 429 or a guard 403.
     */
    fun triggerDemoAlarm() {
        if (_state.value.isTriggeringDemoAlarm) return
        viewModelScope.launch {
            _state.update { it.copy(isTriggeringDemoAlarm = true, demoAlarmMessage = null) }
            val message =
                try {
                    val alarm = client.triggerDemoAlarm()
                    loadFirstPage()
                    if (alarm.keyword.isBlank()) "Demo-Alarm ausgelöst" else "Demo-Alarm ausgelöst: ${alarm.keyword}"
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    e.userMessage("Demo-Alarm konnte nicht ausgelöst werden")
                }
            _state.update { it.copy(isTriggeringDemoAlarm = false, demoAlarmMessage = message) }
        }
    }

    fun consumeDemoAlarmMessage() {
        _state.update { it.copy(demoAlarmMessage = null) }
    }

    fun loadMore() {
        val current = _state.value
        if (current.isLoadingMore || !current.canLoadMore || current.initial !is Loadable.Success) return
        viewModelScope.launch {
            _state.update { it.copy(isLoadingMore = true, loadMoreError = null) }
            try {
                val page =
                    client.searchInterventions(
                        limit = InterventionGrouping.PAGE_SIZE,
                        offset = _state.value.items.size,
                    )
                _state.update {
                    it.copy(
                        items = InterventionGrouping.dedupe(it.items + page.alarms),
                        total = page.total,
                        isLoadingMore = false,
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isLoadingMore = false,
                        loadMoreError = e.userMessage("Einsätze konnten nicht geladen werden"),
                    )
                }
            }
        }
    }

    private suspend fun loadFirstPage() {
        try {
            val page = client.searchInterventions(limit = InterventionGrouping.PAGE_SIZE, offset = 0)
            _state.update {
                it.copy(
                    initial = Loadable.Success(Unit),
                    items = InterventionGrouping.dedupe(page.alarms),
                    total = page.total,
                    loadMoreError = null,
                )
            }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            _state.update { it.copy(initial = Loadable.Error(e.userMessage("Einsätze konnten nicht geladen werden"))) }
        }
    }
}
