package lu.osc.oscar.domain

import lu.osc.oscar.data.model.AlarmResponseAnswer
import lu.osc.oscar.data.model.AlarmResponseCounts
import lu.osc.oscar.data.model.PendingAlarmResponse
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** `responseRate` cases match `frontend/src/lib/alarm-responses-api.ts`. */
class AlarmResponseRoundsTest {
    @Test
    fun `response rate is answered over eligible, rounded`() {
        val rate =
            AlarmResponseRounds.responseRate(
                AlarmResponseCounts(coming = 2, notComing = 1, noAnswer = 3, eligible = 6),
            )
        assertEquals(3, rate.answered)
        assertEquals(6, rate.eligible)
        assertEquals(50, rate.percent)
        assertEquals("3 / 6 Rückmeldungen · 50 %", rate.label)
        // 2/3 = 66.67 → 67, 1/8 = 12.5 → 13 (half up, like Math.round).
        assertEquals(
            67,
            AlarmResponseRounds.responseRate(AlarmResponseCounts(coming = 2, noAnswer = 1, eligible = 3)).percent,
        )
        assertEquals(
            13,
            AlarmResponseRounds.responseRate(AlarmResponseCounts(coming = 1, noAnswer = 7, eligible = 8)).percent,
        )
    }

    @Test
    fun `no eligible members is zero percent`() {
        val rate = AlarmResponseRounds.responseRate(AlarmResponseCounts())
        assertEquals(0, rate.percent)
        assertEquals(0f, rate.fraction)
        assertEquals("0 / 0 Rückmeldungen · 0 %", rate.label)
    }

    @Test
    fun `overlay takes the first unanswered open round, newest first`() {
        val items =
            listOf(
                round("answered", until = LATER, answer = AlarmResponseAnswer.COMING),
                round("expired", until = EARLIER),
                round("newest-open", until = LATER),
                round("older-open", until = LATER),
            )
        assertEquals("newest-open", AlarmResponseRounds.nextUnanswered(items, NOW)?.alarmId)
        assertEquals("older-open", AlarmResponseRounds.nextUnanswered(items, NOW, skip = setOf("newest-open"))?.alarmId)
        assertNull(AlarmResponseRounds.nextUnanswered(items.take(2), NOW))
        // At respondUntil the round is gone.
        assertNull(AlarmResponseRounds.nextUnanswered(listOf(round("x", until = AT_NOW)), NOW))
    }

    @Test
    fun `dashboard keeps answered open rounds and drops expired ones`() {
        val items =
            listOf(
                round("answered", until = LATER, answer = AlarmResponseAnswer.NOT_COMING),
                round("expired", until = EARLIER),
            )
        assertEquals(listOf("answered"), AlarmResponseRounds.open(items, NOW).map { it.alarmId })
    }

    @Test
    fun `countdown rounds up to whole seconds`() {
        assertEquals(0L, AlarmResponseRounds.secondsLeft(EARLIER, NOW))
        assertEquals(300L, AlarmResponseRounds.secondsLeft(LATER, NOW))
        assertEquals("5:00", AlarmResponseRounds.formatCountdown(300))
        assertEquals("0:09", AlarmResponseRounds.formatCountdown(9))
        assertEquals("1:00:05", AlarmResponseRounds.formatCountdown(3605))
    }

    private fun round(
        id: String,
        until: String,
        answer: String? = null,
    ) = PendingAlarmResponse(
        alarmId = id,
        incidentNumber = "2026-$id",
        respondUntil = until,
        role = "backup",
        myAnswer = answer,
    )

    private companion object {
        const val AT_NOW = "2026-10-12T12:00:00Z"
        const val EARLIER = "2026-10-12T11:59:00Z"
        const val LATER = "2026-10-12T12:05:00Z"
        val NOW: Long = requireNotNull(Formatters.epochMillis(AT_NOW)) { "fixture parses" }
    }
}
