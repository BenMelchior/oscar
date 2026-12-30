package lu.osc.oscar.domain

import lu.osc.oscar.data.model.RecurrenceFreq
import lu.osc.oscar.data.model.RecurrenceRule
import lu.osc.oscar.data.model.RecurrenceWeekday
import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.LocalDate
import java.time.ZoneId

class RecurrenceTest {
    private val zone = ZoneId.of("Europe/Luxembourg")
    private val start = LocalDate.of(2026, 10, 6) // a Tuesday

    @Test
    fun `weekdayOf is Monday-first`() {
        assertEquals(RecurrenceWeekday.TU, Recurrence.weekdayOf(start))
        assertEquals(RecurrenceWeekday.SU, Recurrence.weekdayOf(LocalDate.of(2026, 10, 11)))
    }

    @Test
    fun `describe weekly with explicit days and until`() {
        val rule =
            RecurrenceRule(
                RecurrenceFreq.WEEKLY,
                2,
                listOf(RecurrenceWeekday.MO, RecurrenceWeekday.WE),
                until = "2026-12-31T22:59:59Z",
            )
        assertEquals("Alle 2 Wochen am Mo, Mi · bis 31.12.2026", Recurrence.describe(rule, start, zone))
    }

    @Test
    fun `describe falls back to the start weekday and counts`() {
        assertEquals(
            "Wöchentlich am Di · 1 Termin",
            Recurrence.describe(RecurrenceRule(RecurrenceFreq.WEEKLY, 1, emptyList(), count = 1), start, zone),
        )
        assertEquals(
            "Täglich · 10 Termine",
            Recurrence.describe(RecurrenceRule(RecurrenceFreq.DAILY, 1, emptyList(), count = 10), start, zone),
        )
        assertEquals(
            "Monatlich am 6.",
            Recurrence.describe(RecurrenceRule(RecurrenceFreq.MONTHLY, 1, emptyList()), start, zone),
        )
        assertEquals(
            "Alle 3 Jahre am 06.10.",
            Recurrence.describe(RecurrenceRule(RecurrenceFreq.YEARLY, 3, emptyList()), start, zone),
        )
    }

    @Test
    fun `defaultRule seeds weekly with the start weekday`() {
        assertEquals(listOf(RecurrenceWeekday.TU), Recurrence.defaultRule(RecurrenceFreq.WEEKLY, start).byWeekday)
        assertEquals(emptyList<RecurrenceWeekday>(), Recurrence.defaultRule(RecurrenceFreq.DAILY, start).byWeekday)
    }
}
