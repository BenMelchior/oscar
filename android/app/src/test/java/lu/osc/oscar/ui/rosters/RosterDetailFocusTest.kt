package lu.osc.oscar.ui.rosters

import lu.osc.oscar.data.model.RosterShift
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

/** The day carried over from the roster switcher, against the running shift's focus. */
class RosterDetailFocusTest {
    private val zone = ZoneId.of("Europe/Luxembourg")
    private val today = LocalDate.of(2026, 10, 27)
    private val now = Instant.parse("2026-10-27T09:00:00Z")
    private val state = RosterDetailUiState(pagerAnchor = today).withSelectedDay(today)
    private val running = RosterShift("s1", "2026-10-27T05:00:00Z", "2026-10-27T17:00:00Z", "COMPLETE")

    @Test
    fun `initial day today focuses the running shift and scrolls to it`() {
        val next = state.withFocus(listOf(running), initialDay = today, at = now, zone = zone)
        assertEquals(today, next.selectedDay)
        assertTrue(next.scrollToCurrentPending)
    }

    @Test
    fun `initial day in the past is selected without scrolling`() {
        val day = today.minusDays(3)
        val next = state.withFocus(listOf(running), initialDay = day, at = now, zone = zone)
        assertEquals(day, next.selectedDay)
        assertEquals(LocalDate.of(2026, 10, 19), next.weekStart)
        assertFalse(next.scrollToCurrentPending)
    }

    @Test
    fun `initial day outside the pager is clamped`() {
        val next = state.withFocus(emptyList(), initialDay = LocalDate.of(2030, 1, 1), at = now, zone = zone)
        assertEquals(LocalDate.of(2028, 10, 26), next.selectedDay)
        assertFalse(next.scrollToCurrentPending)
    }
}
