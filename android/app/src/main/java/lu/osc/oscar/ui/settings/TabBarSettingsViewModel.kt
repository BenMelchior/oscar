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
import lu.osc.oscar.data.model.PatchUserPreferencesRequest
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.userMessage
import lu.osc.oscar.ui.navigation.AppRouter
import lu.osc.oscar.ui.navigation.MainTab

data class TabBarSettingsUiState(
    val tabs: List<MainTab> = MainTab.entries.toList(),
    val isSaving: Boolean = false,
    val message: String? = null,
) {
    /** Optional pages not in the bar, in menu order. */
    val hiddenTabs: List<MainTab> get() = MainTab.entries.filter { it !in tabs }
}

/**
 * "Navigationsleiste": Übersicht and Dienstpläne always, plus 0–3 optional pages. Every change
 * applies to the bar at once and PATCHes `mobileTabBar`; a failed save rolls back to the last
 * saved bar. A drag previews its moves locally and saves once on release.
 */
class TabBarSettingsViewModel(
    private val client: ApiClient,
    private val router: AppRouter,
) : ViewModel() {
    private val _state = MutableStateFlow(TabBarSettingsUiState())
    val state: StateFlow<TabBarSettingsUiState> = _state.asStateFlow()

    private val _userUpdates = MutableSharedFlow<User>(extraBufferCapacity = 4)
    val userUpdates: SharedFlow<User> = _userUpdates.asSharedFlow()

    private val mutex = Mutex()
    private var generation = 0
    private var saved: List<MainTab> = MainTab.entries.toList()
    private var initialised = false

    fun syncUser(user: User) {
        if (initialised) return
        initialised = true
        saved = MainTab.barFromIds(user.mobileTabBar)
        _state.update { it.copy(tabs = saved) }
    }

    fun consumeMessage() = _state.update { it.copy(message = null) }

    /** Up/down buttons: move and save. */
    fun move(
        fromIndex: Int,
        toIndex: Int,
    ) {
        previewMove(fromIndex, toIndex)
        save()
    }

    /** While dragging: reorder the bar without saving. */
    fun previewMove(
        fromIndex: Int,
        toIndex: Int,
    ) {
        val tabs = _state.value.tabs
        if (fromIndex !in tabs.indices || toIndex !in tabs.indices || fromIndex == toIndex) return
        val next = tabs.toMutableList().apply { add(toIndex, removeAt(fromIndex)) }
        _state.update { it.copy(tabs = next) }
        router.setBarTabs(next)
    }

    fun remove(tab: MainTab) {
        if (tab.isRequired) return
        apply(_state.value.tabs - tab)
        save()
    }

    fun add(tab: MainTab) {
        val tabs = _state.value.tabs
        if (tab in tabs || tabs.size >= MainTab.MAX_BAR_COUNT) return
        apply(tabs + tab)
        save()
    }

    private fun apply(next: List<MainTab>) {
        _state.update { it.copy(tabs = next) }
        router.setBarTabs(next)
    }

    /**
     * Saves the current bar. PATCHes are serialised and a superseded one is skipped, so the
     * server ends on the newest bar and an older answer never overwrites it.
     */
    fun save() {
        val next = _state.value.tabs
        // Back to the saved bar while an older save is still queued or in flight: save again,
        // or that older bar would win.
        if (next == saved && !_state.value.isSaving) return
        val current = ++generation
        _state.update { it.copy(isSaving = true) }
        viewModelScope.launch {
            mutex.withLock {
                if (current != generation) return@withLock
                try {
                    val user = client.patchPreferences(PatchUserPreferencesRequest(mobileTabBar = next.map { it.id }))
                    saved = MainTab.barFromIds(user.mobileTabBar)
                    if (current == generation) {
                        _userUpdates.emit(user)
                        _state.update { it.copy(isSaving = false) }
                    }
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    if (current == generation) {
                        router.setBarTabs(saved)
                        _state.update {
                            it.copy(
                                tabs = saved,
                                isSaving = false,
                                message = e.userMessage("Navigationsleiste konnte nicht gespeichert werden"),
                            )
                        }
                    }
                }
            }
        }
    }
}
