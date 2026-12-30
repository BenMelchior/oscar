package lu.osc.oscar.ui.alarmresponse

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.AlarmResponseRoundsStore
import lu.osc.oscar.data.ApiException
import lu.osc.oscar.data.model.AlarmResponseAnswer
import lu.osc.oscar.data.model.PendingAlarmResponse
import lu.osc.oscar.domain.AlarmPermissions
import lu.osc.oscar.domain.AlarmResponseRounds
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.domain.userMessage
import lu.osc.oscar.ui.navigation.AppRouter
import lu.osc.oscar.ui.navigation.MainTab
import lu.osc.oscar.ui.navigation.PendingNavigation

data class AlarmResponseOverlayUiState(
    /** The round being asked about; `null` hides the overlay. */
    val round: PendingAlarmResponse? = null,
    /** The answer currently being sent. */
    val submitting: String? = null,
    /** Inline error of the last answer; the buttons stay enabled for a retry. */
    val error: String? = null,
    /** The window closed under the user (409): the notice stays briefly, then the overlay closes. */
    val isExpired: Boolean = false,
) {
    val isVisible: Boolean get() = round != null
    val buttonsEnabled: Boolean get() = submitting == null && !isExpired
}

/**
 * Port of `AlarmResponseOverlay.tsx`: the first unanswered open round of
 * [AlarmResponseRoundsStore] (newest first), one at a time, until it is answered or its window
 * ends. There is no dismiss — only an answer, or `respondUntil`, closes it.
 */
class AlarmResponseOverlayViewModel(
    private val store: AlarmResponseRoundsStore,
    private val router: AppRouter,
    private val now: () -> Long = System::currentTimeMillis,
) : ViewModel() {
    private val _state = MutableStateFlow(AlarmResponseOverlayUiState())
    val state: StateFlow<AlarmResponseOverlayUiState> = _state.asStateFlow()

    /** Rounds closed after a 409; dropped again once the backend no longer lists them. */
    private val closed = mutableSetOf<String>()
    private var expiryJob: Job? = null

    init {
        viewModelScope.launch {
            store.rounds.collect { items ->
                closed.retainAll(items.map { it.alarmId }.toSet())
                reevaluate()
            }
        }
    }

    fun refresh() {
        viewModelScope.launch { store.refresh() }
    }

    /** `coming` | `coming_later` | `not_coming`; [permissions] decide where "not coming" leads. */
    fun respond(
        answer: String,
        permissions: List<String>,
    ) {
        val current = _state.value
        val round = current.round ?: return
        if (!current.buttonsEnabled) return
        viewModelScope.launch {
            _state.update { it.copy(submitting = answer, error = null) }
            try {
                store.submit(round.alarmId, answer)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                if (e is ApiException && e.status == HTTP_CONFLICT) {
                    closeExpired(round.alarmId)
                } else {
                    _state.update {
                        it.copy(submitting = null, error = e.userMessage("Rückmeldung konnte nicht gespeichert werden"))
                    }
                }
                return@launch
            }
            _state.update { it.copy(submitting = null) }
            navigationAfter(answer, round.alarmId, permissions)?.let(router::push)
            reevaluate()
            store.refresh()
        }
    }

    private suspend fun closeExpired(alarmId: String) {
        _state.update { it.copy(submitting = null, isExpired = true, error = "Die Rückmeldefrist ist abgelaufen") }
        delay(EXPIRED_NOTICE_MS)
        closed.add(alarmId)
        _state.update { it.copy(isExpired = false) }
        reevaluate()
        store.refresh()
    }

    /** Picks the round to show; leaves a round alone while its answer or 409 notice is in flight. */
    private fun reevaluate() {
        val current = _state.value
        if (current.submitting != null || current.isExpired) return
        val next = AlarmResponseRounds.nextUnanswered(store.rounds.value, now(), closed)
        _state.update {
            if (it.round?.alarmId == next?.alarmId) it.copy(round = next) else AlarmResponseOverlayUiState(round = next)
        }
        scheduleExpiry(next)
    }

    /** Hides the overlay at `respondUntil` (there is no push or SSE when a round expires). */
    private fun scheduleExpiry(round: PendingAlarmResponse?) {
        expiryJob?.cancel()
        val until = round?.let { Formatters.epochMillis(it.respondUntil) } ?: return
        expiryJob =
            viewModelScope.launch {
                delay((until - now()).coerceAtLeast(0L) + EXPIRY_SLACK_MS)
                reevaluate()
            }
    }

    companion object {
        private const val HTTP_CONFLICT = 409

        /**
         * "Coming" opens the intervention page (now accessible; one already on screen reloads),
         * "not coming" stays on the current screen with `alarms:view_details`, else goes to the
         * dashboard. `null` = stay.
         */
        fun navigationAfter(
            answer: String,
            alarmId: String,
            permissions: List<String>?,
        ): PendingNavigation? =
            when {
                AlarmResponseAnswer.grantsDetailAccess(answer) -> PendingNavigation.OpenIntervention(alarmId)
                AlarmPermissions.canViewAlarmDetails(permissions) -> null
                else -> PendingNavigation.SelectTab(MainTab.OVERVIEW)
            }

        private const val EXPIRED_NOTICE_MS = 2_500L
        private const val EXPIRY_SLACK_MS = 50L
    }
}
