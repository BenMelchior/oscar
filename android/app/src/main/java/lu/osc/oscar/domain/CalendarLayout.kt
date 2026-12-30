package lu.osc.oscar.domain

import lu.osc.oscar.data.model.CalendarEvent
import java.time.LocalDate
import java.time.ZoneId
import java.time.temporal.ChronoUnit

/** A timed event clipped to one day column of the week. */
data class TimedSegment(
    val event: CalendarEvent,
    val dayIndex: Int,
    val startMin: Int,
    val endMin: Int,
)

data class PositionedSegment(
    val segment: TimedSegment,
    val col: Int,
    val cols: Int,
)

/** An all-day (or multi-day) event as a bar across day columns, inclusive indices. */
data class AllDaySpan(
    val event: CalendarEvent,
    val fromDay: Int,
    val toDay: Int,
    val lane: Int,
)

data class WeekSplit(
    val timed: List<TimedSegment>,
    val allDay: List<AllDaySpan>,
)

/** Port of `frontend/src/lib/calendar-layout.ts`. */
object CalendarLayout {
    private fun dayIndexOf(
        day: LocalDate,
        gridStart: LocalDate,
    ): Int = ChronoUnit.DAYS.between(gridStart, day).toInt()

    /** Events shown in each cell: whole-day events first, then by start, then by summary. */
    fun monthCells(
        events: List<CalendarEvent>,
        days: List<LocalDate>,
        zone: ZoneId = ZoneId.systemDefault(),
    ): List<List<CalendarEvent>> {
        if (days.isEmpty()) return emptyList()
        val cells = days.map { mutableListOf<CalendarEvent>() }
        val gridStart = days[0]
        for (event in events) {
            val start = CalendarDates.eventStart(event, zone) ?: continue
            val end = CalendarDates.eventEnd(event, zone) ?: continue
            val lastInstant = maxOf(start, end.minusNanos(1_000_000))
            val first = maxOf(0, dayIndexOf(start.toLocalDate(), gridStart))
            val last = minOf(days.size - 1, dayIndexOf(lastInstant.toLocalDate(), gridStart))
            for (i in first..last) cells[i] += event
        }
        val comparator =
            compareBy<CalendarEvent>(
                { if (CalendarDates.spansWholeDay(it, zone)) 0 else 1 },
                { it.startAt },
                { it.summary },
            )
        return cells.map { it.sortedWith(comparator) }
    }

    /** Events of each day of a week (stacked phone layout), sorted like month cells. */
    fun dayLists(
        events: List<CalendarEvent>,
        days: List<LocalDate>,
        zone: ZoneId = ZoneId.systemDefault(),
    ): List<List<CalendarEvent>> = monthCells(events, days, zone)

    /** Split the week's events into timed segments (per day) and all-day spans with lanes. */
    fun splitWeekEvents(
        events: List<CalendarEvent>,
        weekStart: LocalDate,
        zone: ZoneId = ZoneId.systemDefault(),
    ): WeekSplit {
        val timed = mutableListOf<TimedSegment>()
        val spans = mutableListOf<Triple<CalendarEvent, Int, Int>>()
        val weekStartInstant = weekStart.atStartOfDay(zone)
        val weekEndInstant = weekStart.plusDays(7).atStartOfDay(zone)

        for (event in events) {
            val start = CalendarDates.eventStart(event, zone) ?: continue
            val end = CalendarDates.eventEnd(event, zone) ?: continue
            if (!end.isAfter(weekStartInstant) || !start.isBefore(weekEndInstant)) continue

            if (CalendarDates.spansWholeDay(event, zone)) {
                val lastInstant = end.minusNanos(1_000_000)
                spans +=
                    Triple(
                        event,
                        maxOf(0, dayIndexOf(start.toLocalDate(), weekStart)),
                        minOf(6, dayIndexOf(lastInstant.toLocalDate(), weekStart)),
                    )
                continue
            }

            val dayIndex = dayIndexOf(start.toLocalDate(), weekStart)
            if (dayIndex < 0 || dayIndex > 6) continue
            val startMin = CalendarDates.minutesOfDay(start)
            val endMin =
                if (start.toLocalDate() == end.toLocalDate()) {
                    maxOf(startMin + 15, CalendarDates.minutesOfDay(end))
                } else {
                    CalendarDates.MINUTES_PER_DAY
                }
            timed += TimedSegment(event, dayIndex, startMin, minOf(endMin, CalendarDates.MINUTES_PER_DAY))
        }

        val sortedSpans = spans.sortedWith(compareBy({ it.second }, { -it.third }, { it.first.summary }))
        val laneEnds = mutableListOf<Int>()
        val allDay =
            sortedSpans.map { (event, from, to) ->
                var lane = laneEnds.indexOfFirst { it < from }
                if (lane == -1) {
                    lane = laneEnds.size
                    laneEnds += to
                } else {
                    laneEnds[lane] = to
                }
                AllDaySpan(event, from, to, lane)
            }
        return WeekSplit(timed, allDay)
    }

    /** Side-by-side columns for overlapping segments of one day (transitive clusters). */
    fun layoutColumns(segments: List<TimedSegment>): List<PositionedSegment> {
        val sorted = segments.sortedWith(compareBy({ it.startMin }, { -(it.endMin - it.startMin) }))
        val out = mutableListOf<PositionedSegment>()
        var cluster = mutableListOf<Pair<TimedSegment, Int>>()
        var columnEnds = mutableListOf<Int>()
        var clusterEnd = -1

        fun flush() {
            val cols = columnEnds.size
            for ((seg, col) in cluster) out += PositionedSegment(seg, col, cols)
            cluster = mutableListOf()
            columnEnds = mutableListOf()
        }

        for (seg in sorted) {
            if (cluster.isNotEmpty() && seg.startMin >= clusterEnd) flush()
            var col = columnEnds.indexOfFirst { it <= seg.startMin }
            if (col == -1) {
                col = columnEnds.size
                columnEnds += seg.endMin
            } else {
                columnEnds[col] = seg.endMin
            }
            cluster += seg to col
            clusterEnd = maxOf(clusterEnd, seg.endMin)
        }
        flush()
        return out
    }
}
