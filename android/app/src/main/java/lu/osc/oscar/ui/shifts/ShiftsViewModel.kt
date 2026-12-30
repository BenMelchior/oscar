package lu.osc.oscar.ui.shifts

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.model.ShiftListItem
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.loadable

data class ShiftsUiState(
    val shifts: Loadable<List<ShiftListItem>> = Loadable.Loading,
    val expandedRows: Set<String> = emptySet(),
    val isRefreshing: Boolean = false,
)

class ShiftsViewModel(
    private val client: ApiClient,
) : ViewModel() {
    private val _state = MutableStateFlow(ShiftsUiState())
    val state: StateFlow<ShiftsUiState> = _state.asStateFlow()

    private var started = false

    fun start() {
        if (started) return
        started = true
        viewModelScope.launch { load() }
    }

    fun retry() {
        _state.update { it.copy(shifts = Loadable.Loading) }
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

    fun toggleRow(key: String) {
        _state.update {
            it.copy(
                expandedRows =
                    if (key in
                        it.expandedRows
                    ) {
                        it.expandedRows - key
                    } else {
                        it.expandedRows + key
                    },
            )
        }
    }

    private suspend fun load() {
        val result = loadable("Schichten konnten nicht geladen werden") { client.myShifts("current") }
        _state.update { it.copy(shifts = result) }
    }
}
