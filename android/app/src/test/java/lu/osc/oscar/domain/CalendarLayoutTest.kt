package lu.osc.oscar.domain

import lu.osc.oscar.data.model.CalendarEvent
import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.LocalDate
import java.time.ZoneId

class CalendarLayoutTest {
    private val zone = ZoneId.of("Europe/Luxembourg")
    private val monday = LocalDate.of(2026, 10, 5)
    private val week = CalendarDates.weekDays(monday)

    private fun event(
        id: String,
        start: String,
        end: String,
        allDay: Boolean = false,
        summary: String = id,
    ) = CalendarEvent(
        id = id,
        uid = id,
        calendarId = "c",
        summary = summary,
        startAt = start,
        endAt = end,
        allDay = allDay,
    )

    @Test
    fun `monthCells puts a multi-day event into every covered cell, whole-day first`() {
        val allDay = event("a", "2026-10-05T22:00:00Z", "2026-10-07T22:00:00Z", allDay = true) // Tue + Wed
        val timed = event("t", "2026-10-06T07:00:00Z", "2026-10-06T08:00:00Z")
        val early = event("e", "2026-10-06T05:00:00Z", "2026-10-06T06:00:00Z")
        val cells = CalendarLayout.monthCells(listOf(timed, early, allDay), week, zone)
        assertEquals(emptyList<CalendarEvent>(), cells[0])
        assertEquals(listOf("a", "e", "t"), cells[1].map { it.id })
        assertEquals(listOf("a"), cells[2].map { it.id })
        assertEquals(emptyList<CalendarEvent>(), cells[3])
    }

    @Test
    fun `splitWeekEvents clips spans to the week and assigns lanes`() {
        val spanA = event("a", "2026-10-03T22:00:00Z", "2026-10-07T22:00:00Z", allDay = true) // Sat → Wed
        val spanB = event("b", "2026-10-05T22:00:00Z", "2026-10-06T22:00:00Z", allDay = true) // Tue
        val spanC = event("c", "2026-10-08T22:00:00Z", "2026-10-09T22:00:00Z", allDay = true) // Fri
        val timed = event("t", "2026-10-06T07:00:00Z", "2026-10-06T07:05:00Z")
        val outside = event("o", "2026-10-12T07:00:00Z", "2026-10-12T08:00:00Z")
        val split = CalendarLayout.splitWeekEvents(listOf(spanB, spanA, spanC, timed, outside), monday, zone)

        assertEquals(listOf("a", "b", "c"), split.allDay.map { it.event.id })
        assertEquals(0, split.allDay[0].fromDay)
        assertEquals(2, split.allDay[0].toDay)
        assertEquals(0, split.allDay[0].lane)
        assertEquals(1, split.allDay[1].lane)
        assertEquals(0, split.allDay[2].lane)

        assertEquals(1, split.timed.size)
        assertEquals(1, split.timed[0].dayIndex)
        assertEquals(9 * 60, split.timed[0].startMin)
        assertEquals(9 * 60 + 15, split.timed[0].endMin)
    }

    @Test
    fun `layoutColumns shares the cluster width between overlapping segments`() {
        fun seg(
            id: String,
            start: Int,
            end: Int,
        ) = TimedSegment(event(id, "2026-10-06T07:00:00Z", "2026-10-06T08:00:00Z"), 1, start, end)
        val positioned =
            CalendarLayout.layoutColumns(
                listOf(seg("a", 540, 600), seg("b", 570, 630), seg("c", 700, 760)),
            )
        val byId = positioned.associateBy { it.segment.event.id }
        assertEquals(0, byId.getValue("a").col)
        assertEquals(1, byId.getValue("b").col)
        assertEquals(2, byId.getValue("a").cols)
        assertEquals(0, byId.getValue("c").col)
        assertEquals(1, byId.getValue("c").cols)
    }
}
