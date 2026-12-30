package lu.osc.oscar.ui.navigation

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/**
 * A navigation request from outside the NavHost: a notification tap, a warm-start `oscar://`
 * link, or the feedback overlay after an answer.
 */
sealed interface PendingNavigation {
    data class OpenIntervention(
        val alarmId: String,
    ) : PendingNavigation

    data class SelectTab(
        val tab: MainTab,
    ) : PendingNavigation

    data class OpenActivitySurvey(
        val activityId: String,
    ) : PendingNavigation

    /** A `oscar://…` URI matched against the destinations' deep links. */
    data class DeepLink(
        val uri: String,
    ) : PendingNavigation
}

/**
 * Context-free navigation state shared between [lu.osc.oscar.MainActivity] and the
 * Compose NavHost. Requests are buffered until the session is restored, so a
 * cold-start notification tap still lands on the right screen (SPEC.md behaviour 8).
 */
class AppRouter {
    private val _selectedTab = MutableStateFlow(MainTab.OVERVIEW)

    /** Any page; one that isn't in [barTabs] shows with no bar item selected. */
    val selectedTab: StateFlow<MainTab> = _selectedTab.asStateFlow()

    private val _barTabs = MutableStateFlow(MainTab.entries.toList())

    /** The user's `mobileTabBar`, set from the signed-in user. */
    val barTabs: StateFlow<List<MainTab>> = _barTabs.asStateFlow()

    /** Where Back from an off-bar page returns to. */
    private var lastBarTab = MainTab.OVERVIEW

    private val _pending = MutableStateFlow<PendingNavigation?>(null)
    val pending: StateFlow<PendingNavigation?> = _pending.asStateFlow()

    fun selectTab(tab: MainTab) {
        if (tab in _barTabs.value) lastBarTab = tab
        _selectedTab.value = tab
    }

    /** System Back on an off-bar page; false when the selected page is in the bar. */
    fun backToBar(): Boolean {
        if (_selectedTab.value in _barTabs.value) return false
        _selectedTab.value = lastBarTab
        return true
    }

    /** A selected bar tab that drops out of the bar gives way to the first one. */
    fun setBarTabs(tabs: List<MainTab>) {
        val previous = _barTabs.value
        if (tabs == previous || tabs.isEmpty()) return
        _barTabs.value = tabs
        if (lastBarTab !in tabs) lastBarTab = tabs.first()
        val selected = _selectedTab.value
        if (selected in previous && selected !in tabs) _selectedTab.value = tabs.first()
    }

    fun push(navigation: PendingNavigation) {
        _pending.value = navigation
    }

    fun consume(navigation: PendingNavigation) {
        _pending.update { if (it == navigation) null else it }
    }

    /** On sign-out nothing from the previous session may leak into the next one. */
    fun reset() {
        _selectedTab.value = MainTab.OVERVIEW
        _barTabs.value = MainTab.entries.toList()
        lastBarTab = MainTab.OVERVIEW
        _pending.value = null
    }
}
