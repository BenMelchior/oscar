package lu.osc.oscar.domain

import lu.osc.oscar.data.model.CalendarEvent
import java.time.DayOfWeek
import java.time.Duration
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.time.temporal.TemporalAdjusters

enum class CalendarView { WEEK, MONTH }

/** Port of `frontend/src/lib/calendar-dates.ts`. Dates are device-local; the backend stores UTC. */
object CalendarDates {
    const val MINUTES_PER_DAY = 24 * 60
    val WEEKDAY_SHORT: List<String> = listOf("Mo", "Di", "Mi", "Do", "Fr", "Sa", "So")

    private val monthTitle = DateTimeFormatter.ofPattern("LLLL yyyy", Formatters.locale)
    private val fullDate = DateTimeFormatter.ofPattern("dd.MM.yyyy", Formatters.locale)
    private val dayHeading = DateTimeFormatter.ofPattern("EEE, d. MMM", Formatters.locale)
    private val longDate = DateTimeFormatter.ofPattern("EEEE, dd.MM.yyyy", Formatters.locale)

    fun startOfWeek(day: LocalDate): LocalDate = day.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))

    fun startOfMonth(day: LocalDate): LocalDate = day.withDayOfMonth(1)

    fun weekDays(monday: LocalDate): List<LocalDate> = (0L until 7L).map { monday.plusDays(it) }

    /** 42 days (6 Monday-first rows) covering the month of [anchor]. */
    fun monthGridDays(anchor: LocalDate): List<LocalDate> {
        val first = startOfWeek(startOfMonth(anchor))
        return (0L until 42L).map { first.plusDays(it) }
    }

    fun toDateKey(day: LocalDate): String = day.toString()

    fun parseDateKey(key: String): LocalDate? = runCatching { LocalDate.parse(key) }.getOrNull()

    fun formatTime(value: ZonedDateTime): String = Formatters.formatTime(value)

    fun formatLongDate(day: LocalDate): String = day.format(longDate)

    /** `Mo., 6. Okt.`, prefixed with `Heute · ` on the current day. */
    fun formatDayHeading(
        day: LocalDate,
        today: LocalDate = LocalDate.now(),
    ): String {
        val label = day.format(dayHeading)
        return if (day == today) "Heute · $label" else label
    }

    /** Month: `Oktober 2026`; week: `06.10.2026 – 12.10.2026` ([end] is exclusive). */
    fun formatRangeTitle(
        start: LocalDate,
        end: LocalDate,
        view: CalendarView,
    ): String {
        if (view == CalendarView.MONTH) return start.format(monthTitle)
        val last = end.minusDays(1)
        return "${start.format(fullDate)} – ${last.format(fullDate)}"
    }

    /**
     * The backend stores all-day events as Europe/Luxembourg dates (`services/ics.rs`):
     * `startAt` is Luxembourg midnight, `endAt` the exclusive next midnight. Read them in
     * that zone and keep the *calendar date* on this device, otherwise a phone west of
     * Luxembourg shows (and on re-save, stores) the event one day early.
     */
    val ALL_DAY_ZONE: ZoneId = ZoneId.of("Europe/Luxembourg")

    /** Start of [event] as shown in [zone]; all-day events keep their Luxembourg date. */
    fun eventStart(
        event: CalendarEvent,
        zone: ZoneId = ZoneId.systemDefault(),
    ): ZonedDateTime? = boundary(event.startAt, event.allDay, zone)

    /** Exclusive end of [event] as shown in [zone]; all-day events keep their Luxembourg date. */
    fun eventEnd(
        event: CalendarEvent,
        zone: ZoneId = ZoneId.systemDefault(),
    ): ZonedDateTime? = boundary(event.endAt, event.allDay, zone)

    fun boundary(
        value: String?,
        allDay: Boolean,
        zone: ZoneId = ZoneId.systemDefault(),
    ): ZonedDateTime? =
        if (allDay) {
            Formatters.zoned(value, ALL_DAY_ZONE)?.toLocalDate()?.atStartOfDay(zone)
        } else {
            Formatters.zoned(value, zone)
        }

    fun formatEventTime(
        event: CalendarEvent,
        zone: ZoneId = ZoneId.systemDefault(),
    ): String {
        val start = eventStart(event, zone) ?: return "-"
        val end = eventEnd(event, zone) ?: return "-"
        if (event.allDay) {
            val days = Math.round(Duration.between(start, end).toMillis() / 86_400_000.0)
            return if (days > 1) "Ganztägig · $days Tage" else "Ganztägig"
        }
        return if (start.toLocalDate() == end.toLocalDate()) {
            "${formatTime(start)} – ${formatTime(end)}"
        } else {
            "${formatTime(start)} – ${Formatters.formatShortDate(end.toLocalDate())} ${formatTime(end)}"
        }
    }

    /** A timed event that spans a day boundary or lasts a day or longer belongs in the all-day row. */
    fun spansWholeDay(
        event: CalendarEvent,
        zone: ZoneId = ZoneId.systemDefault(),
    ): Boolean {
        if (event.allDay) return true
        val start = eventStart(event, zone) ?: return false
        val end = eventEnd(event, zone) ?: return false
        val lasting = Duration.between(start, end).toMillis() >= 86_400_000L
        return lasting || start.toLocalDate() != end.minusNanos(1_000_000).toLocalDate()
    }

    fun minutesOfDay(value: ZonedDateTime): Int = value.hour * 60 + value.minute
}
