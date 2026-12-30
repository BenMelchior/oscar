package lu.osc.oscar.ui.activities

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.model.ActivityDetail
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.loadable
import lu.osc.oscar.domain.userMessage

data class ActivitySurveyUiState(
    val detail: Loadable<ActivityDetail> = Loadable.Loading,
    val isRefreshing: Boolean = false,
    val isPending: Boolean = false,
    /** Error of the last Anmelden / Abmelden; the loaded detail stays on screen. */
    val error: String? = null,
)

/** One activity's survey as a member sees it: current answer plus Anmelden / Abmelden. */
class ActivitySurveyViewModel(
    private val client: ApiClient,
) : ViewModel() {
    private val _state = MutableStateFlow(ActivitySurveyUiState())
    val state: StateFlow<ActivitySurveyUiState> = _state.asStateFlow()

    private var activityId: String? = null

    fun start(activityId: String) {
        if (this.activityId == activityId) return
        this.activityId = activityId
        _state.update { ActivitySurveyUiState() }
        viewModelScope.launch { load() }
    }

    fun retry() {
        _state.update { it.copy(detail = Loadable.Loading, error = null) }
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

    /** `present` | `excused`. */
    fun respond(answer: String) {
        val id = activityId ?: return
        if (_state.value.isPending) return
        viewModelScope.launch {
            _state.update { it.copy(isPending = true, error = null) }
            try {
                client.respondToActivitySurvey(id, answer)
                load()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update { it.copy(error = e.userMessage("Antwort konnte nicht gespeichert werden")) }
            } finally {
                _state.update { it.copy(isPending = false) }
            }
        }
    }

    private suspend fun load() {
        val id = activityId ?: return
        val result = loadable("Aktivität konnte nicht geladen werden") { client.activity(id) }
        // An offline refresh keeps the last loaded state on screen; only the first load shows the error.
        _state.update {
            if (result is Loadable.Error && it.detail is Loadable.Success) {
                it.copy(error = result.message)
            } else {
                it.copy(detail = result)
            }
        }
    }
}
