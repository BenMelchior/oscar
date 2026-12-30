package lu.osc.oscar.ui.interventions

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.model.AlarmResponseContext
import lu.osc.oscar.data.model.AlarmResponsesSummary
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.loadable

data class AlarmResponseUiState(
    /** Counts, rate and names; the section only shows when `hasRound`. */
    val summary: Loadable<AlarmResponsesSummary> = Loadable.Loading,
    /**
     * The caller's own answer, read-only. `null` when they were not asked (not in the alarm
     * group, on-duty crew included — the endpoint answers 403) or it could not be loaded.
     */
    val myResponse: AlarmResponseContext? = null,
)

/**
 * The feedback block of the intervention page. Read-only on purpose: the answer is changed in
 * the overlay or the dashboard box while the round is open, never here (UI-only lock).
 */
class AlarmResponseViewModel(
    private val client: ApiClient,
) : ViewModel() {
    private val _state = MutableStateFlow(AlarmResponseUiState())
    val state: StateFlow<AlarmResponseUiState> = _state.asStateFlow()

    private var alarmId: String? = null

    fun start(alarmId: String) {
        if (this.alarmId == alarmId) return
        this.alarmId = alarmId
        _state.update { AlarmResponseUiState() }
        viewModelScope.launch { load() }
    }

    /** Pull-to-refresh of the intervention page; a failed reload keeps what is on screen. */
    fun refresh() {
        viewModelScope.launch { load() }
    }

    private suspend fun load() =
        coroutineScope {
            val id = alarmId ?: return@coroutineScope
            val summary = async { loadable("Rückmeldungen konnten nicht geladen werden") { client.alarmResponses(id) } }
            val mine =
                async {
                    try {
                        client.alarmResponseContext(id)
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Exception) {
                        null
                    }
                }
            val summaryResult = summary.await()
            val mineResult = mine.await()
            _state.update {
                it.copy(
                    summary =
                        if (summaryResult is Loadable.Error &&
                            it.summary is Loadable.Success
                        ) {
                            it.summary
                        } else {
                            summaryResult
                        },
                    myResponse = mineResult ?: it.myResponse.takeIf { summaryResult is Loadable.Error },
                )
            }
        }
}
