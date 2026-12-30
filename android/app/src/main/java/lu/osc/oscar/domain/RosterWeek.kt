package lu.osc.oscar.domain

import lu.osc.oscar.data.model.RosterShift
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.temporal.ChronoUnit
import java.time.temporal.TemporalAdjusters

/** Port of `mobile/src/utils/rosterWeek.ts` on `java.time`. Weeks start on Monday. */
object RosterWeek {
    val DAY_NAMES: List<String> = listOf("Mo", "Di", "Mi", "Do", "Fr", "Sa", "So")

    fun mondayOf(day: LocalDate): LocalDate = day.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))

    fun weekDates(monday: LocalDate): List<LocalDate> = (0L until 7L).map { monday.plusDays(it) }

    /** The detail pager covers `anchor − span … anchor + span` days; mirrored by iOS `RosterWeek`. */
    const val PAGER_SPAN_DAYS = 730L
    const val PAGER_PAGE_COUNT = (2 * PAGER_SPAN_DAYS + 1).toInt()

    fun pageForDay(
        day: LocalDate,
        anchor: LocalDate,
    ): Int = (ChronoUnit.DAYS.between(anchor, day) + PAGER_SPAN_DAYS).coerceIn(0L, PAGER_PAGE_COUNT - 1L).toInt()

    fun dayForPage(
        page: Int,
        anchor: LocalDate,
    ): LocalDate = anchor.plusDays(page - PAGER_SPAN_DAYS)

    fun isInPager(
        day: LocalDate,
        anchor: LocalDate,
    ): Boolean = !day.isBefore(anchor.minusDays(PAGER_SPAN_DAYS)) && !day.isAfter(anchor.plusDays(PAGER_SPAN_DAYS))

    /** `day` itself when inside the pager, otherwise the nearest edge day. */
    fun clampToPager(
        day: LocalDate,
        anchor: LocalDate,
    ): LocalDate = dayForPage(pageForDay(day, anchor), anchor)

    /** Inclusive on both ends, like the Expo helper. */
    fun isActive(
        startAt: String,
        endAt: String,
        at: Instant = Instant.now(),
    ): Boolean {
        val start = Formatters.epochMillis(startAt) ?: return false
        val end = Formatters.epochMillis(endAt) ?: return false
        val now = at.toEpochMilli()
        return now in start..end
    }

    fun findCurrentShift(
        shifts: List<RosterShift>,
        at: Instant = Instant.now(),
    ): RosterShift? = shifts.firstOrNull { isActive(it.startAt, it.endAt, at) }

    fun shiftOverlapsDay(
        startAt: String,
        endAt: String,
        day: LocalDate,
        zone: ZoneId = ZoneId.systemDefault(),
    ): Boolean {
        val start = Formatters.epochMillis(startAt) ?: return false
        val end = Formatters.epochMillis(endAt) ?: return false
        val dayStart = day.atStartOfDay(zone).toInstant().toEpochMilli()
        val dayEnd =
            day
                .atTime(LocalTime.of(23, 59, 59, 999_000_000))
                .atZone(zone)
                .toInstant()
                .toEpochMilli()
        return start <= dayEnd && end >= dayStart
    }

    fun shiftOverlapsWeek(
        startAt: String,
        endAt: String,
        weekStart: LocalDate,
        zone: ZoneId = ZoneId.systemDefault(),
    ): Boolean {
        val start = Formatters.epochMillis(startAt) ?: return false
        val end = Formatters.epochMillis(endAt) ?: return false
        val weekStartMillis = weekStart.atStartOfDay(zone).toInstant().toEpochMilli()
        val weekEndMillis =
            weekStart
                .plusDays(6)
                .atTime(LocalTime.of(23, 59, 59, 999_000_000))
                .atZone(zone)
                .toInstant()
                .toEpochMilli()
        return start <= weekEndMillis && end >= weekStartMillis
    }

    /** The calendar day to show for an in-progress shift (prefers today when it overlaps). */
    fun focusDayForShift(
        shift: RosterShift,
        at: Instant = Instant.now(),
        zone: ZoneId = ZoneId.systemDefault(),
    ): LocalDate {
        val today = at.atZone(zone).toLocalDate()
        if (isActive(shift.startAt, shift.endAt, at) && shiftOverlapsDay(shift.startAt, shift.endAt, today, zone)) {
            return today
        }
        return Formatters.zoned(shift.startAt, zone)?.toLocalDate() ?: today
    }
}
