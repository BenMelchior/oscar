package lu.osc.oscar.domain

import lu.osc.oscar.data.model.RosterAssignment
import lu.osc.oscar.data.model.RosterShift
import lu.osc.oscar.data.model.ShiftListItem
import lu.osc.oscar.data.model.UnitRosterUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant
import java.time.ZoneId

class ShiftBlocksTest {
    private val unitA = UnitRosterUnit(id = "a", name = "A")
    private val unitB = UnitRosterUnit(id = "b", name = "B")

    private fun team(vararg handles: String) =
        handles.mapIndexed { i, h ->
            RosterAssignment(positionName = "P$i", positionOrder = i, userHandle = h, userDisplayName = h)
        }

    private fun item(
        unit: UnitRosterUnit,
        id: String,
        start: String,
        end: String,
        status: String = "COMPLETE",
        team: List<RosterAssignment> = team("x"),
    ) = ShiftListItem(unit, RosterShift(id, start, end, status, team))

    @Test
    fun `contiguous shifts of one unit form one block, gaps or other units start a new one`() {
        val blocks =
            ShiftBlocks.groupContiguousShiftBlocks(
                listOf(
                    item(unitA, "2", "2026-10-06T14:00:00Z", "2026-10-06T20:00:00Z"),
                    item(unitA, "1", "2026-10-06T08:00:00Z", "2026-10-06T14:00:00Z"),
                    item(unitB, "3", "2026-10-08T08:00:00Z", "2026-10-08T14:00:00Z"),
                    item(unitA, "4", "2026-10-07T08:00:00Z", "2026-10-07T14:00:00Z"),
                ),
            )
        assertEquals(3, blocks.size)
        assertEquals(listOf("1", "2"), blocks[0].segments.map { it.shift.id })
        assertEquals(listOf("4"), blocks[1].segments.map { it.shift.id })
        assertEquals("b", blocks[2].unit.id)
    }

    @Test
    fun `same team merges into one row and the row status follows the segment covering now`() {
        val now = Instant.parse("2026-10-06T15:00:00Z")
        val rows =
            ShiftBlocks.mergeSameTeamContiguousRows(
                listOf(
                    item(
                        unitA,
                        "1",
                        "2026-10-06T08:00:00Z",
                        "2026-10-06T14:00:00Z",
                        status = "COMPLETE",
                        team = team("a", "b"),
                    ),
                    item(
                        unitA,
                        "2",
                        "2026-10-06T14:00:00Z",
                        "2026-10-06T20:00:00Z",
                        status = "PARTIAL",
                        team = team("a", "b"),
                    ),
                    item(
                        unitA,
                        "3",
                        "2026-10-06T20:00:00Z",
                        "2026-10-07T08:00:00Z",
                        status = "EMPTY",
                        team = team("c"),
                    ),
                ),
                now,
            )
        assertEquals(2, rows.size)
        assertEquals("1-2", rows[0].rowKey)
        assertEquals("2026-10-06T20:00:00Z", rows[0].endAt)
        assertEquals("PARTIAL", rows[0].status)
        assertEquals("3", rows[1].rowKey)
    }

    @Test
    fun `anchor is the earliest start and local day comparison honours the zone`() {
        val zone = ZoneId.of("Europe/Luxembourg")
        val block =
            ShiftContiguousBlock(
                unitA,
                listOf(
                    item(unitA, "2", "2026-10-06T14:00:00Z", "2026-10-06T20:00:00Z"),
                    item(unitA, "1", "2026-10-06T08:00:00Z", "2026-10-06T14:00:00Z"),
                ),
            )
        assertEquals("2026-10-06T08:00:00Z", ShiftBlocks.blockCalendarAnchor(block))
        // 23:30 UTC is already the next day in Luxembourg.
        assertFalse(ShiftBlocks.sameLocalCalendarDay("2026-10-06T23:30:00Z", "2026-10-06T08:00:00Z", zone))
        assertTrue(ShiftBlocks.sameLocalCalendarDay("2026-10-06T21:30:00Z", "2026-10-06T08:00:00Z", zone))
    }

    @Test
    fun `empty input yields no rows`() {
        assertTrue(ShiftBlocks.mergeSameTeamContiguousRows(emptyList()).isEmpty())
    }
}
