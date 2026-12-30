package lu.osc.oscar.domain

import lu.osc.oscar.data.model.InterventionListItem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.ZoneId

class InterventionGroupingTest {
    private fun item(
        id: String,
        at: String?,
    ) = InterventionListItem(id = id, incidentNumber = "N$id", alarmDatetime = at)

    @Test
    fun `page size is 25 and hasMore compares loaded against total`() {
        assertEquals(25, InterventionGrouping.PAGE_SIZE)
        assertTrue(InterventionGrouping.hasMore(25, 26))
        assertFalse(InterventionGrouping.hasMore(26, 26))
    }

    @Test
    fun `dedupe keeps the first occurrence`() {
        val items = listOf(item("a", null), item("b", null), item("a", "2026-10-06T10:00:00Z"))
        assertEquals(listOf("a", "b"), InterventionGrouping.dedupe(items).map { it.id })
    }

    @Test
    fun `sections group by UTC date, newest first, unknown dates last`() {
        val sections =
            InterventionGrouping.sections(
                listOf(
                    item("1", "2026-10-05T23:30:00Z"),
                    item("2", "2026-10-06T00:30:00+02:00"),
                    item("3", null),
                    item("4", "2026-10-06T10:00:00Z"),
                ),
            )
        assertEquals(listOf("2026-10-06", "2026-10-05", "unknown"), sections.map { it.dateKey })
        assertEquals(listOf("4"), sections[0].items.map { it.id })
        // 00:30+02:00 is 22:30 UTC the day before.
        assertEquals(listOf("1", "2"), sections[1].items.map { it.id })
        assertEquals("Ohne Datum", sections[2].title)
        assertEquals("Dienstag, 06.10.2026", sections[0].title)
    }

    @Test
    fun `time formatting is local and tolerant`() {
        assertEquals(
            "12:00",
            InterventionGrouping.formatInterventionTime("2026-10-06T10:00:00Z", ZoneId.of("Europe/Luxembourg")),
        )
        assertEquals("-", InterventionGrouping.formatInterventionTime(null))
        assertEquals("-", InterventionGrouping.formatInterventionTime("garbage"))
    }
}
