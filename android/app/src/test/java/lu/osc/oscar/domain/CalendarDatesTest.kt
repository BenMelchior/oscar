package lu.osc.oscar.domain

import lu.osc.oscar.data.model.CalendarEvent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDate
import java.time.ZoneId

class CalendarDatesTest {
    private val zone = ZoneId.of("Europe/Luxembourg")

    private fun event(
        start: String,
        end: String,
        allDay: Boolean = false,
    ) = CalendarEvent(
        id = "1",
        uid = "u",
        calendarId = "c",
        summary = "S",
        startAt = start,
        endAt = end,
        allDay = allDay,
    )

    @Test
    fun `month grid is 42 Monday-first days covering the month`() {
        val days = CalendarDates.monthGridDays(LocalDate.of(2026, 10, 15))
        assertEquals(42, days.size)
        assertEquals(LocalDate.of(2026, 9, 28), days.first())
        assertEquals(LocalDate.of(2026, 11, 8), days.last())
        assertTrue(days.contains(LocalDate.of(2026, 10, 31)))
    }

    @Test
    fun `range titles`() {
        assertEquals(
            "Oktober 2026",
            CalendarDates.formatRangeTitle(LocalDate.of(2026, 10, 1), LocalDate.of(2026, 11, 9), CalendarView.MONTH),
        )
        assertEquals(
            "05.10.2026 – 11.10.2026",
            CalendarDates.formatRangeTitle(LocalDate.of(2026, 10, 5), LocalDate.of(2026, 10, 12), CalendarView.WEEK),
        )
    }

    @Test
    fun `day heading marks today`() {
        val today = LocalDate.of(2026, 10, 6)
        assertEquals("Heute · Di., 6. Okt.", CalendarDates.formatDayHeading(today, today))
        assertEquals("Mo., 5. Okt.", CalendarDates.formatDayHeading(LocalDate.of(2026, 10, 5), today))
    }

    @Test
    fun `event time formatting`() {
        assertEquals(
            "Ganztägig",
            CalendarDates.formatEventTime(event("2026-10-05T22:00:00Z", "2026-10-06T22:00:00Z", allDay = true), zone),
        )
        assertEquals(
            "Ganztägig · 3 Tage",
            CalendarDates.formatEventTime(event("2026-10-05T22:00:00Z", "2026-10-08T22:00:00Z", allDay = true), zone),
        )
        assertEquals(
            "09:00 – 10:30",
            CalendarDates.formatEventTime(event("2026-10-06T07:00:00Z", "2026-10-06T08:30:00Z"), zone),
        )
        assertEquals(
            "23:00 – 07.10. 01:00",
            CalendarDates.formatEventTime(event("2026-10-06T21:00:00Z", "2026-10-06T23:00:00Z"), zone),
        )
    }

    @Test
    fun `spansWholeDay for timed events crossing midnight or lasting a day`() {
        assertFalse(CalendarDates.spansWholeDay(event("2026-10-06T07:00:00Z", "2026-10-06T08:00:00Z"), zone))
        assertTrue(CalendarDates.spansWholeDay(event("2026-10-06T21:00:00Z", "2026-10-06T23:00:00Z"), zone))
        assertTrue(CalendarDates.spansWholeDay(event("2026-10-06T07:00:00Z", "2026-10-07T07:00:00Z"), zone))
        // Ends exactly at local midnight: still the same day.
        assertFalse(CalendarDates.spansWholeDay(event("2026-10-06T20:00:00Z", "2026-10-06T22:00:00Z"), zone))
    }
}
