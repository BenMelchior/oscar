package lu.osc.oscar.domain

import lu.osc.oscar.data.model.CalendarEvent
import lu.osc.oscar.data.model.CalendarListItem
import lu.osc.oscar.data.model.RecurrenceFreq
import lu.osc.oscar.data.model.RecurrenceRule
import lu.osc.oscar.data.model.RecurrenceWeekday
import lu.osc.oscar.data.model.UpsertEventRequest
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZonedDateTime

enum class EndMode { NEVER, UNTIL, COUNT }

/** The slot a new event is pre-filled with ([end] exclusive). */
data class EventDefaults(
    val start: ZonedDateTime,
    val end: ZonedDateTime,
    val allDay: Boolean,
)

class EventFormException(
    message: String,
) : Exception(message)

/** Port of `EventFormState` in `frontend/src/components/calendar/EventDialog.tsx`. */
data class EventFormState(
    val calendarId: String,
    val summary: String,
    val location: String,
    val description: String,
    val allDay: Boolean,
    val startDate: LocalDate,
    val startTime: LocalTime,
    /** All-day: the inclusive last day. */
    val endDate: LocalDate,
    val endTime: LocalTime,
    /** `null` = "Nie". */
    val repeat: RecurrenceFreq?,
    val interval: String,
    val weekdays: List<RecurrenceWeekday>,
    val endMode: EndMode,
    val until: LocalDate?,
    val count: String,
) {
    companion object {
        const val SUMMARY_MAX = 500
        const val LOCATION_MAX = 500
        const val DESCRIPTION_MAX = 5000
    }
}

object EventForm {
    private val defaultStartTime: LocalTime = LocalTime.of(9, 0)
    private val defaultEndTime: LocalTime = LocalTime.of(10, 0)

    private fun ruleFields(
        rule: RecurrenceRule?,
        zone: ZoneId,
    ): EventFormState.() -> EventFormState =
        {
            if (rule == null) {
                copy(
                    repeat = null,
                    interval = "1",
                    weekdays = emptyList(),
                    endMode = EndMode.NEVER,
                    until = null,
                    count = "10",
                )
            } else {
                val until = rule.until?.let { Formatters.zoned(it, zone)?.toLocalDate() }
                copy(
                    repeat = rule.freq,
                    interval = (if (rule.interval > 0) rule.interval else 1).toString(),
                    weekdays = rule.byWeekday,
                    endMode =
                        when {
                            until != null -> EndMode.UNTIL
                            rule.count != null && rule.count > 0 -> EndMode.COUNT
                            else -> EndMode.NEVER
                        },
                    until = until,
                    count = rule.count?.takeIf { it > 0 }?.toString() ?: "10",
                )
            }
        }

    private fun blank(
        calendarId: String,
        start: ZonedDateTime,
        end: ZonedDateTime,
        allDay: Boolean,
    ) = EventFormState(
        calendarId = calendarId,
        summary = "",
        location = "",
        description = "",
        allDay = allDay,
        startDate = start.toLocalDate(),
        startTime = start.toLocalTime(),
        endDate = end.toLocalDate(),
        endTime = end.toLocalTime(),
        repeat = null,
        interval = "1",
        weekdays = emptyList(),
        endMode = EndMode.NEVER,
        until = null,
        count = "10",
    )

    /** Pre-fills from an existing event, else from [defaults] and the first writable calendar. */
    fun initial(
        event: CalendarEvent?,
        writable: List<CalendarListItem>,
        defaults: EventDefaults,
        zone: ZoneId = ZoneId.systemDefault(),
    ): EventFormState {
        if (event != null) {
            val start = CalendarDates.eventStart(event, zone) ?: defaults.start
            val end = CalendarDates.eventEnd(event, zone) ?: defaults.end
            // All-day end is exclusive on the wire; show the inclusive last day.
            val shownEnd = if (event.allDay) end.minusNanos(1_000_000) else end
            val base =
                blank(event.calendarId, start, shownEnd, event.allDay).copy(
                    summary = event.summary,
                    location = event.location ?: "",
                    description = event.description ?: "",
                )
            // An all-day series' `until` was written as 23:59:59 Luxembourg time.
            return ruleFields(event.rrule, if (event.allDay) CalendarDates.ALL_DAY_ZONE else zone)(base)
        }
        val shownEnd = if (defaults.allDay) defaults.end.minusNanos(1_000_000) else defaults.end
        return blank(writable.firstOrNull()?.id ?: "", defaults.start, shownEnd, defaults.allDay)
    }

    /** Ganztägig toggle: date-only ↔ 09:00/10:00, keeping end after start. */
    fun toggleAllDay(
        state: EventFormState,
        allDay: Boolean,
    ): EventFormState {
        if (allDay) return state.copy(allDay = true)
        val start = state.startDate.atTime(defaultStartTime)
        var end = state.endDate.atTime(defaultEndTime)
        if (!end.isAfter(start)) end = start.plusHours(1)
        return state.copy(
            allDay = false,
            startTime = start.toLocalTime(),
            endDate = end.toLocalDate(),
            endTime = end.toLocalTime(),
        )
    }

    /** Local start the recurrence preview and weekday default are derived from. */
    fun startDateTime(
        state: EventFormState,
        zone: ZoneId = ZoneId.systemDefault(),
    ): ZonedDateTime =
        if (state.allDay) state.startDate.atStartOfDay(zone) else state.startDate.atTime(state.startTime).atZone(zone)

    fun buildRule(
        state: EventFormState,
        start: ZonedDateTime,
        zone: ZoneId = ZoneId.systemDefault(),
    ): RecurrenceRule? {
        val freq = state.repeat ?: return null
        val interval = state.interval.trim().toIntOrNull()
        if (interval == null || interval < 1 || interval > 99) {
            throw EventFormException("Wiederholungsintervall muss zwischen 1 und 99 liegen")
        }
        var rule =
            RecurrenceRule(
                freq = freq,
                interval = interval,
                byWeekday =
                    if (freq == RecurrenceFreq.WEEKLY) {
                        state.weekdays.ifEmpty { listOf(Recurrence.weekdayOf(start.toLocalDate())) }
                    } else {
                        emptyList()
                    },
                until = null,
                count = null,
            )
        when (state.endMode) {
            EndMode.UNTIL -> {
                val untilDay = state.until ?: throw EventFormException("Enddatum der Wiederholung ungültig")
                val until = untilDay.atTime(LocalTime.of(23, 59, 59)).atZone(zone)
                if (until.isBefore(start)) throw EventFormException("Enddatum der Wiederholung liegt vor dem Beginn")
                rule = rule.copy(until = Formatters.iso(until.toInstant()))
            }

            EndMode.COUNT -> {
                val count = state.count.trim().toIntOrNull()
                if (count == null || count < 1 ||
                    count > 999
                ) {
                    throw EventFormException("Anzahl muss zwischen 1 und 999 liegen")
                }
                rule = rule.copy(count = count)
            }

            EndMode.NEVER -> {
                Unit
            }
        }
        return rule
    }

    /** Validates and builds the wire payload with the German messages of `EventDialog.tsx`. */
    fun buildPayload(
        state: EventFormState,
        zone: ZoneId = ZoneId.systemDefault(),
    ): UpsertEventRequest {
        val summary = state.summary.trim()
        if (summary.isEmpty()) throw EventFormException("Titel erforderlich")
        val location = state.location.trim().ifEmpty { null }
        val description = state.description.trim().ifEmpty { null }

        if (state.allDay) {
            // The backend takes the Luxembourg date of these instants, so build them there:
            // noon is safely inside the chosen day; end is exclusive (+1 day). Device-local noon
            // would land on the neighbouring Luxembourg date far enough east or west.
            val dayZone = CalendarDates.ALL_DAY_ZONE
            val startAt = state.startDate.atTime(12, 0).atZone(dayZone)
            val endInclusive = state.endDate.atTime(12, 0).atZone(dayZone)
            val endAt = endInclusive.plusDays(1)
            val startDay = state.startDate.atStartOfDay(dayZone)
            return UpsertEventRequest(
                summary = summary,
                description = description,
                location = location,
                startAt = Formatters.iso(startAt.toInstant()),
                endAt = Formatters.iso(endAt.toInstant()),
                allDay = true,
                rrule = buildRule(state, startDay, dayZone),
            )
        }
        val startAt = state.startDate.atTime(state.startTime).atZone(zone)
        val endAt = state.endDate.atTime(state.endTime).atZone(zone)
        if (!endAt.isAfter(startAt)) throw EventFormException("Ende muss nach dem Beginn liegen")
        return UpsertEventRequest(
            summary = summary,
            description = description,
            location = location,
            startAt = Formatters.iso(startAt.toInstant()),
            endAt = Formatters.iso(endAt.toInstant()),
            allDay = false,
            rrule = buildRule(state, startAt, zone),
        )
    }

    /** Live `describeRecurrence` text, or `null` while the rule is incomplete or off. */
    fun preview(
        state: EventFormState,
        zone: ZoneId = ZoneId.systemDefault(),
    ): String? {
        if (state.repeat == null) return null
        val start = startDateTime(state, zone)
        return try {
            buildRule(state, start, zone)?.let { Recurrence.describe(it, start.toLocalDate(), zone) }
        } catch (e: EventFormException) {
            null
        }
    }
}
