package lu.osc.oscar.data

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import lu.osc.oscar.data.model.AlarmResponseContext
import lu.osc.oscar.data.model.PendingAlarmResponse
import java.util.concurrent.atomic.AtomicInteger

/**
 * The caller's open feedback rounds (`GET /api/alarms/pending-responses?includeAnswered=true`,
 * newest first), shared by the full-screen overlay and the dashboard box so an answer given in
 * one shows in the other at once. Refreshed on sign-in, on every foreground, on a push tap and
 * with the dashboard poll — there is no SSE on mobile. Always talks to the active account's
 * server; [clear] runs on every switch.
 */
class AlarmResponseRoundsStore(
    private val session: SessionManager,
) {
    private val _rounds = MutableStateFlow<List<PendingAlarmResponse>>(emptyList())
    val rounds: StateFlow<List<PendingAlarmResponse>> = _rounds.asStateFlow()

    /** Bumped by [clear], so a fetch still running at sign-out cannot refill the list. */
    private val generation = AtomicInteger(0)

    /** Best effort: a failed fetch keeps the last list; the push is the primary channel. */
    suspend fun refresh() {
        val started = generation.get()
        val client = session.activeClient.value ?: return
        val items =
            try {
                client.pendingAlarmResponses(includeAnswered = true)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                return
            }
        if (generation.get() == started) _rounds.value = items
    }

    /**
     * `PUT /api/alarms/{id}/responses/me`; throws [ApiException] (409 once the window closed).
     * The own answer is patched in right away; counts follow with the next [refresh].
     */
    suspend fun submit(
        alarmId: String,
        answer: String,
    ): AlarmResponseContext {
        val client = session.activeClient.value ?: throw ApiException(401, "Nicht angemeldet.")
        val context = client.submitAlarmResponse(alarmId, answer)
        _rounds.update { items ->
            items.map {
                if (it.alarmId ==
                    alarmId
                ) {
                    it.copy(myAnswer = context.myAnswer, respondedAt = context.respondedAt)
                } else {
                    it
                }
            }
        }
        return context
    }

    /** On sign-out or an account switch nothing from the previous session may leak into the next one. */
    fun clear() {
        generation.incrementAndGet()
        _rounds.value = emptyList()
    }
}
