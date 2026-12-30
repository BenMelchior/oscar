package lu.osc.oscar.ui.rosters

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.model.RosterUnit
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.loadable

data class RostersUiState(
    val units: Loadable<List<RosterUnit>> = Loadable.Loading,
    /** "Alle Fahrzeuge anzeigen" — only offered with `rosters:view_all`. */
    val showAll: Boolean = false,
    val isRefreshing: Boolean = false,
)

class RostersViewModel(
    private val client: ApiClient,
) : ViewModel() {
    private val _state = MutableStateFlow(RostersUiState())
    val state: StateFlow<RostersUiState> = _state.asStateFlow()

    private var started = false

    fun start() {
        if (started) return
        started = true
        viewModelScope.launch { load() }
    }

    fun retry() {
        _state.update { it.copy(units = Loadable.Loading) }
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

    fun setShowAll(showAll: Boolean) {
        _state.update { it.copy(showAll = showAll) }
    }

    private suspend fun load() {
        val result = loadable("Dienstpläne konnten nicht geladen werden") { client.units() }
        _state.update { it.copy(units = result) }
    }
}
