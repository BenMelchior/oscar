package lu.osc.oscar.domain

import lu.osc.oscar.data.model.CalendarEvent
import lu.osc.oscar.data.model.CalendarListItem
import lu.osc.oscar.data.model.RecurrenceFreq
import lu.osc.oscar.data.model.RecurrenceRule
import lu.osc.oscar.data.model.RecurrenceWeekday
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

class EventFormTest {
    private val zone = ZoneId.of("Europe/Luxembourg")
    private val writable = listOf(CalendarListItem(id = "cal-1", name = "Team", canWrite = true))
    private val defaults =
        EventDefaults(
            start = LocalDate.of(2026, 10, 6).atTime(9, 0).atZone(zone),
            end = LocalDate.of(2026, 10, 6).atTime(10, 0).atZone(zone),
            allDay = false,
        )

    private fun expectError(
        message: String,
        block: () -> Unit,
    ) {
        try {
            block()
            fail("expected EventFormException: $message")
        } catch (e: EventFormException) {
            assertEquals(message, e.message)
        }
    }

    @Test
    fun `initial create form uses the defaults and the first writable calendar`() {
        val form = EventForm.initial(null, writable, defaults, zone)
        assertEquals("cal-1", form.calendarId)
        assertEquals(LocalTime.of(9, 0), form.startTime)
        assertEquals(LocalTime.of(10, 0), form.endTime)
        assertNull(form.repeat)
        assertFalse(form.allDay)
    }

    @Test
    fun `initial edit form shows the inclusive last day of an all-day event`() {
        val event =
            CalendarEvent(
                id = "e",
                uid = "e",
                calendarId = "cal-1",
                summary = "Urlaub",
                startAt = "2026-10-05T22:00:00Z",
                endAt = "2026-10-07T22:00:00Z",
                allDay = true,
                isRecurring = true,
                rrule = RecurrenceRule(RecurrenceFreq.WEEKLY, 2, listOf(RecurrenceWeekday.TU), count = 5),
            )
        val form = EventForm.initial(event, writable, defaults, zone)
        assertTrue(form.allDay)
        assertEquals(LocalDate.of(2026, 10, 6), form.startDate)
        assertEquals(LocalDate.of(2026, 10, 7), form.endDate)
        assertEquals(RecurrenceFreq.WEEKLY, form.repeat)
        assertEquals("2", form.interval)
        assertEquals(EndMode.COUNT, form.endMode)
        assertEquals("5", form.count)
    }

    /** All-day events are Luxembourg dates; a phone in California must neither shift nor re-save them a day early. */
    @Test
    fun `all-day event keeps its Luxembourg date in a zone west of Luxembourg`() {
        val pacific = ZoneId.of("America/Los_Angeles")
        val event =
            CalendarEvent(
                id = "e",
                uid = "e",
                calendarId = "cal-1",
                summary = "Tag der offenen Tür",
                startAt = "2026-10-05T22:00:00Z",
                endAt = "2026-10-06T22:00:00Z",
                allDay = true,
            )
        val form = EventForm.initial(event, writable, defaults, pacific)
        assertEquals(LocalDate.of(2026, 10, 6), form.startDate)
        assertEquals(LocalDate.of(2026, 10, 6), form.endDate)

        val payload = EventForm.buildPayload(form, pacific)
        assertEquals("2026-10-06T10:00:00Z", payload.startAt)
        assertEquals("2026-10-07T10:00:00Z", payload.endAt)

        val days = (0L..6L).map { LocalDate.of(2026, 10, 4).plusDays(it) }
        val cells = CalendarLayout.monthCells(listOf(event), days, pacific)
        assertEquals(listOf(0, 0, 1, 0, 0, 0, 0), cells.map { it.size })
    }

    @Test
    fun `toggleAllDay converts between date-only and 09 to 10`() {
        val timed =
            EventForm
                .initial(
                    null,
                    writable,
                    defaults,
                    zone,
                ).copy(startTime = LocalTime.of(14, 0), endTime = LocalTime.of(15, 0))
        val allDay = EventForm.toggleAllDay(timed, true)
        assertTrue(allDay.allDay)
        val back = EventForm.toggleAllDay(allDay, false)
        assertEquals(LocalTime.of(9, 0), back.startTime)
        assertEquals(LocalTime.of(10, 0), back.endTime)
    }

    @Test
    fun `all-day payload uses local noon and an exclusive end one day later`() {
        val form =
            EventForm
                .initial(
                    null,
                    writable,
                    defaults,
                    zone,
                ).copy(summary = " Übung ", allDay = true, endDate = LocalDate.of(2026, 10, 7))
        val payload = EventForm.buildPayload(form, zone)
        assertEquals("Übung", payload.summary)
        assertEquals("2026-10-06T10:00:00Z", payload.startAt)
        assertEquals("2026-10-08T10:00:00Z", payload.endAt)
        assertTrue(payload.allDay)
        assertNull(payload.rrule)
        assertNull(payload.location)
    }

    @Test
    fun `timed payload builds the recurrence rule with an until at 23 59 59 local`() {
        val form =
            EventForm.initial(null, writable, defaults, zone).copy(
                summary = "Training",
                repeat = RecurrenceFreq.WEEKLY,
                interval = "1",
                weekdays = listOf(RecurrenceWeekday.MO, RecurrenceWeekday.WE),
                endMode = EndMode.UNTIL,
                until = LocalDate.of(2026, 12, 31),
            )
        val payload = EventForm.buildPayload(form, zone)
        assertEquals("2026-10-06T07:00:00Z", payload.startAt)
        assertEquals("2026-10-06T08:00:00Z", payload.endAt)
        val rule = requireNotNull(payload.rrule) { "rule expected" }
        assertEquals(listOf(RecurrenceWeekday.MO, RecurrenceWeekday.WE), rule.byWeekday)
        assertEquals("2026-12-31T22:59:59Z", rule.until)
        assertNull(rule.count)
    }

    @Test
    fun `weekly without chosen days defaults to the weekday of the start`() {
        val form =
            EventForm
                .initial(
                    null,
                    writable,
                    defaults,
                    zone,
                ).copy(summary = "x", repeat = RecurrenceFreq.WEEKLY, weekdays = emptyList())
        assertEquals(listOf(RecurrenceWeekday.TU), EventForm.buildPayload(form, zone).rrule?.byWeekday)
        assertEquals("Wöchentlich am Di", EventForm.preview(form, zone))
    }

    @Test
    fun `validation messages match EventDialog`() {
        val base = EventForm.initial(null, writable, defaults, zone)
        expectError("Titel erforderlich") { EventForm.buildPayload(base.copy(summary = "  "), zone) }
        expectError("Ende muss nach dem Beginn liegen") {
            EventForm.buildPayload(base.copy(summary = "x", endTime = LocalTime.of(9, 0)), zone)
        }
        expectError("Wiederholungsintervall muss zwischen 1 und 99 liegen") {
            EventForm.buildPayload(base.copy(summary = "x", repeat = RecurrenceFreq.DAILY, interval = "100"), zone)
        }
        expectError("Enddatum der Wiederholung ungültig") {
            EventForm.buildPayload(
                base.copy(summary = "x", repeat = RecurrenceFreq.DAILY, endMode = EndMode.UNTIL, until = null),
                zone,
            )
        }
        expectError("Enddatum der Wiederholung liegt vor dem Beginn") {
            EventForm.buildPayload(
                base.copy(
                    summary = "x",
                    repeat = RecurrenceFreq.DAILY,
                    endMode = EndMode.UNTIL,
                    until = LocalDate.of(2026, 10, 5),
                ),
                zone,
            )
        }
        expectError("Anzahl muss zwischen 1 und 999 liegen") {
            EventForm.buildPayload(
                base.copy(summary = "x", repeat = RecurrenceFreq.DAILY, endMode = EndMode.COUNT, count = "0"),
                zone,
            )
        }
        assertNull(EventForm.preview(base.copy(repeat = RecurrenceFreq.DAILY, interval = "abc"), zone))
    }
}
