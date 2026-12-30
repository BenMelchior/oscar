package lu.osc.oscar.domain

import java.time.Instant
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeParseException
import java.util.Locale

/** de-DE formatting of the RFC3339 strings the backend sends. Zone is injectable for tests. */
object Formatters {
    val locale: Locale = Locale.GERMANY

    private val time = DateTimeFormatter.ofPattern("HH:mm", locale)
    private val dateTime = DateTimeFormatter.ofPattern("dd.MM.yy HH:mm", locale)
    private val weekdayDateTime = DateTimeFormatter.ofPattern("EE, dd.MM.yyyy HH:mm", locale)
    private val shiftDayHeading = DateTimeFormatter.ofPattern("EEEE, dd.MM.yy", locale)
    private val dayLabel = DateTimeFormatter.ofPattern("EEEE, dd.MM.", locale)
    private val date = DateTimeFormatter.ofPattern("dd.MM.yyyy", locale)
    private val shortDate = DateTimeFormatter.ofPattern("dd.MM.", locale)

    /** RFC3339 with offset or `Z`, fractional seconds allowed. `null` when unparsable. */
    fun parseInstant(value: String?): Instant? {
        if (value.isNullOrBlank()) return null
        return try {
            OffsetDateTime.parse(value).toInstant()
        } catch (e: DateTimeParseException) {
            null
        }
    }

    fun epochMillis(value: String?): Long? = parseInstant(value)?.toEpochMilli()

    fun zoned(
        value: String?,
        zone: ZoneId = ZoneId.systemDefault(),
    ): ZonedDateTime? = parseInstant(value)?.atZone(zone)

    fun iso(instant: Instant): String = DateTimeFormatter.ISO_INSTANT.format(instant)

    /** `HH:mm` or `-`. */
    fun formatTime(
        value: String?,
        zone: ZoneId = ZoneId.systemDefault(),
    ): String = zoned(value, zone)?.format(time) ?: "-"

    fun formatTime(value: ZonedDateTime): String = value.format(time)

    /** `dd.MM.yy HH:mm` or `-` (the Expo `formatDateTime` without the comma). */
    fun formatDateTime(
        value: String?,
        zone: ZoneId = ZoneId.systemDefault(),
    ): String = zoned(value, zone)?.format(dateTime) ?: "-"

    /** `Mi, 12.11.2026 19:00` — activity labels, same shape as the backend's `format_lux_datetime`. */
    fun formatWeekdayDateTime(
        value: String?,
        zone: ZoneId = ZoneId.systemDefault(),
    ): String = zoned(value, zone)?.format(weekdayDateTime)?.replace(".,", ",") ?: "-"

    /**
     * `Fr, 23.10.2026 19:00 – 21:00`, or both full timestamps when the activity spans days —
     * `activityTimeRange` in the web's OpenSurveysWidget.
     */
    fun formatActivityTimeRange(
        startAt: String?,
        endAt: String?,
        zone: ZoneId = ZoneId.systemDefault(),
    ): String {
        val start = zoned(startAt, zone)
        val end = zoned(endAt, zone)
        val endText =
            if (start != null && end != null && start.toLocalDate() == end.toLocalDate()) {
                formatTime(end)
            } else {
                formatWeekdayDateTime(endAt, zone)
            }
        return "${formatWeekdayDateTime(startAt, zone)} – $endText"
    }

    /** `Montag, 06.10.26`. */
    fun formatShiftDayHeading(
        value: String?,
        zone: ZoneId = ZoneId.systemDefault(),
    ): String = zoned(value, zone)?.format(shiftDayHeading) ?: "-"

    /** `Heute` or `Montag, 06.10.` — the overview calendar day label. */
    fun formatDayLabel(
        day: LocalDate,
        today: LocalDate = LocalDate.now(),
    ): String = if (day == today) "Heute" else day.format(dayLabel)

    fun formatDate(day: LocalDate): String = day.format(date)

    fun formatShortDate(day: LocalDate): String = day.format(shortDate)
}

/** Port of `mobile/src/utils/abbreviateName.ts`: "Max Mustermann" → "MUSTERMANN M.". */
fun abbreviateName(displayName: String): String {
    val parts = displayName.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
    if (parts.isEmpty()) return ""
    if (parts.size == 1) return parts[0].uppercase(Locale.GERMANY)
    val firstInitial = parts[0].take(1).uppercase(Locale.GERMANY)
    val surname = parts.drop(1).joinToString(" ").uppercase(Locale.GERMANY)
    return "$surname $firstInitial."
}
