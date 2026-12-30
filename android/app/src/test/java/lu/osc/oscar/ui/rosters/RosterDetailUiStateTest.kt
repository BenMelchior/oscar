package lu.osc.oscar.ui.rosters

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDate

class RosterDetailUiStateTest {
    private val anchor = LocalDate.of(2026, 10, 27)
    private val state = RosterDetailUiState(pagerAnchor = anchor).withSelectedDay(anchor)

    @Test
    fun `selecting a day across a week boundary moves the week`() {
        val next = state.withSelectedDay(LocalDate.of(2026, 11, 2))
        assertEquals(LocalDate.of(2026, 11, 2), next.weekStart)
        assertEquals(LocalDate.of(2026, 10, 26), next.withSelectedDay(LocalDate.of(2026, 11, 1)).weekStart)
    }

    @Test
    fun `selected day is clamped and chevrons stop at the pager edges`() {
        val end = state.withSelectedDay(LocalDate.of(2030, 1, 1))
        assertEquals(LocalDate.of(2028, 10, 26), end.selectedDay)
        assertEquals(LocalDate.of(2028, 10, 23), end.weekStart)
        assertFalse(end.canGoToNextWeek)
        assertTrue(end.canGoToPreviousWeek)

        val start = state.withSelectedDay(LocalDate.of(2020, 1, 1))
        assertEquals(LocalDate.of(2024, 10, 27), start.selectedDay)
        assertEquals(LocalDate.of(2024, 10, 21), start.weekStart)
        assertFalse(start.canGoToPreviousWeek)
        assertTrue(start.canGoToNextWeek)
    }
}
