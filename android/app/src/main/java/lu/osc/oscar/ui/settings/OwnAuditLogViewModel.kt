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
import lu.osc.oscar.data.model.OwnAuditLogEntry
import lu.osc.oscar.domain.userMessage

data class OwnAuditLogUiState(
    val entries: List<OwnAuditLogEntry> = emptyList(),
    val total: Int = 0,
    /** True until the first page arrived. */
    val isLoading: Boolean = true,
    val isRefreshing: Boolean = false,
    val isLoadingMore: Boolean = false,
    /** Set when the first page failed; a failed "load more" only sets [message]. */
    val error: String? = null,
    val message: String? = null,
) {
    val canLoadMore: Boolean get() = entries.size < total
}

/** The member's own audit trail (web `components/OwnAuditLogCard.tsx`). */
class OwnAuditLogViewModel(
    private val client: ApiClient,
) : ViewModel() {
    private val _state = MutableStateFlow(OwnAuditLogUiState())
    val state: StateFlow<OwnAuditLogUiState> = _state.asStateFlow()

    private var started = false

    fun start() {
        if (started) return
        started = true
        viewModelScope.launch { loadFirstPage() }
    }

    fun retry() {
        _state.update { it.copy(isLoading = true, error = null) }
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

    fun loadMore() {
        val current = _state.value
        if (current.isLoadingMore || !current.canLoadMore) return
        viewModelScope.launch {
            _state.update { it.copy(isLoadingMore = true) }
            try {
                val page = client.ownAuditLog(PAGE_SIZE, current.entries.size)
                _state.update { state ->
                    // Entries recorded meanwhile shift the offsets: drop repeats.
                    val known = state.entries.map { it.id }.toSet()
                    state.copy(
                        entries = state.entries + page.items.filter { it.id !in known },
                        total = page.total,
                        isLoadingMore = false,
                    )
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                val text = e.userMessage("Weitere Einträge konnten nicht geladen werden")
                _state.update { it.copy(isLoadingMore = false, message = text) }
            }
        }
    }

    fun consumeMessage() = _state.update { it.copy(message = null) }

    private suspend fun loadFirstPage() {
        try {
            val page = client.ownAuditLog(PAGE_SIZE, 0)
            _state.update { it.copy(entries = page.items, total = page.total, isLoading = false, error = null) }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            val text = e.userMessage("Aktivitätsprotokoll konnte nicht geladen werden")
            _state.update {
                if (it.entries.isEmpty()) {
                    it.copy(isLoading = false, error = text)
                } else {
                    it.copy(isLoading = false, message = text)
                }
            }
        }
    }

    private companion object {
        const val PAGE_SIZE = 25
    }
}
