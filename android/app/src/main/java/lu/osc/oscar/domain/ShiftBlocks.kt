package lu.osc.oscar.domain

import lu.osc.oscar.data.model.RosterAssignment
import lu.osc.oscar.data.model.ShiftListItem
import lu.osc.oscar.data.model.UnitRosterUnit
import java.time.Instant
import java.time.ZoneId

data class ShiftContiguousBlock(
    val unit: UnitRosterUnit,
    val segments: List<ShiftListItem>,
)

data class MergedBlockRow(
    val startAt: String,
    val endAt: String,
    val status: String,
    val assignments: List<RosterAssignment>,
    val rowKey: String,
)

/** Port of `mobile/src/utils/shiftBlocks.ts`. */
object ShiftBlocks {
    private fun millis(value: String): Long = Formatters.epochMillis(value) ?: Long.MIN_VALUE

    private fun fingerprint(assignments: List<RosterAssignment>): String =
        assignments.map { "${it.positionName}\u0000${it.userHandle ?: ""}" }.sorted().joinToString("|")

    fun sameRosterTeam(
        a: List<RosterAssignment>,
        b: List<RosterAssignment>,
    ): Boolean = fingerprint(a) == fingerprint(b)

    /** Consecutive shifts of the same unit whose start is not after the previous end form one block. */
    fun groupContiguousShiftBlocks(items: List<ShiftListItem>): List<ShiftContiguousBlock> {
        val sorted = items.sortedBy { millis(it.shift.startAt) }
        val blocks = mutableListOf<ShiftContiguousBlock>()
        for (item in sorted) {
            val block = blocks.lastOrNull()
            val last = block?.segments?.lastOrNull()
            val contiguous =
                block != null && last != null &&
                    block.unit.id == item.unit.id &&
                    millis(item.shift.startAt) <= millis(last.shift.endAt)
            if (contiguous && block != null) {
                blocks[blocks.lastIndex] = block.copy(segments = block.segments + item)
            } else {
                blocks += ShiftContiguousBlock(item.unit, listOf(item))
            }
        }
        return blocks
    }

    /** Adjacent segments with the same team merge into one row; the row's status follows the segment covering `now`. */
    fun mergeSameTeamContiguousRows(
        segments: List<ShiftListItem>,
        now: Instant = Instant.now(),
    ): List<MergedBlockRow> {
        if (segments.isEmpty()) return emptyList()
        val sorted = segments.sortedBy { millis(it.shift.startAt) }
        val nowMillis = now.toEpochMilli()

        fun coversNow(
            start: String,
            end: String,
        ): Boolean {
            val t0 = millis(start)
            val t1 = millis(end)
            return nowMillis >= t0 && nowMillis < t1
        }

        val out = mutableListOf<MergedBlockRow>()
        var curStart = sorted[0].shift.startAt
        var curEnd = sorted[0].shift.endAt
        var curStatus = sorted[0].shift.status
        var curAssignments = sorted[0].shift.assignments
        val ids = mutableListOf(sorted[0].shift.id)

        for (i in 1 until sorted.size) {
            val seg = sorted[i].shift
            val contiguous = millis(seg.startAt) <= millis(curEnd)
            val sameTeam = sameRosterTeam(curAssignments, seg.assignments)
            if (contiguous && sameTeam) {
                if (millis(seg.endAt) > millis(curEnd)) curEnd = seg.endAt
                ids += seg.id
                if (coversNow(seg.startAt, seg.endAt)) curStatus = seg.status
            } else {
                out += MergedBlockRow(curStart, curEnd, curStatus, curAssignments, ids.joinToString("-"))
                curStart = seg.startAt
                curEnd = seg.endAt
                curStatus = seg.status
                curAssignments = seg.assignments
                ids.clear()
                ids += seg.id
            }
        }
        out += MergedBlockRow(curStart, curEnd, curStatus, curAssignments, ids.joinToString("-"))
        return out
    }

    /** Earliest start of the block — the instant its day heading is derived from. */
    fun blockCalendarAnchor(block: ShiftContiguousBlock): String =
        block.segments
            .minByOrNull { millis(it.shift.startAt) }
            ?.shift
            ?.startAt ?: block.segments
            .first()
            .shift.startAt

    fun sameLocalCalendarDay(
        a: String,
        b: String,
        zone: ZoneId = ZoneId.systemDefault(),
    ): Boolean {
        val da = Formatters.zoned(a, zone)?.toLocalDate() ?: return false
        val db = Formatters.zoned(b, zone)?.toLocalDate() ?: return false
        return da == db
    }
}
