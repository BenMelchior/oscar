package lu.osc.oscar.domain

import lu.osc.oscar.data.model.RosterShift
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

class RosterWeekTest {
    private val zone = ZoneId.of("Europe/Luxembourg")
    private val shift = RosterShift("1", "2026-10-06T06:00:00Z", "2026-10-06T18:00:00Z", "COMPLETE")

    @Test
    fun `mondayOf and weekDates start on Monday`() {
        val sunday = LocalDate.of(2026, 10, 11)
        assertEquals(LocalDate.of(2026, 10, 5), RosterWeek.mondayOf(sunday))
        assertEquals(LocalDate.of(2026, 10, 5), RosterWeek.mondayOf(LocalDate.of(2026, 10, 5)))
        val dates = RosterWeek.weekDates(LocalDate.of(2026, 10, 5))
        assertEquals(7, dates.size)
        assertEquals(LocalDate.of(2026, 10, 11), dates.last())
    }

    @Test
    fun `findCurrentShift is inclusive on both ends`() {
        assertEquals(shift, RosterWeek.findCurrentShift(listOf(shift), Instant.parse("2026-10-06T18:00:00Z")))
        assertEquals(shift, RosterWeek.findCurrentShift(listOf(shift), Instant.parse("2026-10-06T06:00:00Z")))
        assertNull(RosterWeek.findCurrentShift(listOf(shift), Instant.parse("2026-10-06T18:00:01Z")))
    }

    @Test
    fun `overlap checks use local day boundaries`() {
        assertTrue(RosterWeek.shiftOverlapsDay(shift.startAt, shift.endAt, LocalDate.of(2026, 10, 6), zone))
        assertFalse(RosterWeek.shiftOverlapsDay(shift.startAt, shift.endAt, LocalDate.of(2026, 10, 7), zone))
        // 22:30 UTC on the 6th is 00:30 on the 7th in Luxembourg.
        assertTrue(
            RosterWeek.shiftOverlapsDay(
                "2026-10-06T22:30:00Z",
                "2026-10-06T23:30:00Z",
                LocalDate.of(2026, 10, 7),
                zone,
            ),
        )
        assertTrue(RosterWeek.shiftOverlapsWeek(shift.startAt, shift.endAt, LocalDate.of(2026, 10, 5), zone))
        assertFalse(RosterWeek.shiftOverlapsWeek(shift.startAt, shift.endAt, LocalDate.of(2026, 10, 12), zone))
    }

    @Test
    fun `focusDayForShift prefers today for an in-progress shift and the start day otherwise`() {
        val overnight = RosterShift("2", "2026-10-06T18:00:00Z", "2026-10-07T06:00:00Z", "COMPLETE")
        assertEquals(
            LocalDate.of(2026, 10, 7),
            RosterWeek.focusDayForShift(overnight, Instant.parse("2026-10-07T01:00:00Z"), zone),
        )
        assertEquals(
            LocalDate.of(2026, 10, 6),
            RosterWeek.focusDayForShift(overnight, Instant.parse("2026-10-09T01:00:00Z"), zone),
        )
    }

    @Test
    fun `pager covers 1461 pages around the anchor`() {
        assertEquals(1461, RosterWeek.PAGER_PAGE_COUNT)
        val anchor = LocalDate.of(2026, 10, 27)
        assertEquals(730, RosterWeek.pageForDay(anchor, anchor))
        assertEquals(LocalDate.of(2024, 10, 27), RosterWeek.dayForPage(0, anchor))
        assertEquals(LocalDate.of(2028, 10, 26), RosterWeek.dayForPage(1460, anchor))
    }

    @Test
    fun `page and day round trip`() {
        val anchor = LocalDate.of(2026, 10, 27)
        listOf(0, 1, 365, 730, 1000, 1460).forEach { page ->
            assertEquals(page, RosterWeek.pageForDay(RosterWeek.dayForPage(page, anchor), anchor))
        }
    }

    @Test
    fun `pager clamps at both ends`() {
        val anchor = LocalDate.of(2026, 10, 27)
        assertEquals(0, RosterWeek.pageForDay(LocalDate.of(2020, 1, 1), anchor))
        assertEquals(1460, RosterWeek.pageForDay(LocalDate.of(2030, 1, 1), anchor))
        assertEquals(LocalDate.of(2024, 10, 27), RosterWeek.clampToPager(LocalDate.of(2020, 1, 1), anchor))
        assertEquals(LocalDate.of(2028, 10, 26), RosterWeek.clampToPager(LocalDate.of(2030, 1, 1), anchor))
        assertEquals(LocalDate.of(2027, 5, 5), RosterWeek.clampToPager(LocalDate.of(2027, 5, 5), anchor))
        assertTrue(RosterWeek.isInPager(LocalDate.of(2024, 10, 27), anchor))
        assertFalse(RosterWeek.isInPager(LocalDate.of(2024, 10, 26), anchor))
        assertTrue(RosterWeek.isInPager(LocalDate.of(2028, 10, 26), anchor))
        assertFalse(RosterWeek.isInPager(LocalDate.of(2028, 10, 27), anchor))
    }

    @Test
    fun `pager pages cross month and year boundaries`() {
        val anchor = LocalDate.of(2026, 12, 31)
        assertEquals(LocalDate.of(2027, 1, 1), RosterWeek.dayForPage(731, anchor))
        assertEquals(729, RosterWeek.pageForDay(LocalDate.of(2026, 12, 30), anchor))
        assertEquals(790, RosterWeek.pageForDay(LocalDate.of(2027, 3, 1), anchor)) // 31 Jan + 28 Feb + 1
    }
}
