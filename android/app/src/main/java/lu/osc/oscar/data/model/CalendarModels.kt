package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// Shared calendars (handlers/calendars.rs, services/calendars.rs, services/ics.rs) — camelCase.

/** `CalendarListItem`. `kind` is `internal` | `ical`, `access` is `read` | `write` | `manage`. */
@Serializable
data class CalendarListItem(
    @SerialName("id") val id: String,
    @SerialName("name") val name: String,
    @SerialName("description") val description: String? = null,
    @SerialName("color") val color: String = "#3b82f6",
    @SerialName("icon") val icon: String = "calendar",
    @SerialName("kind") val kind: String = "internal",
    @SerialName("access") val access: String = "read",
    @SerialName("canWrite") val canWrite: Boolean = false,
    @SerialName("createdAt") val createdAt: String? = null,
    @SerialName("updatedAt") val updatedAt: String? = null,
) {
    val isIcal: Boolean get() = kind == "ical"
}

@Serializable
enum class RecurrenceFreq {
    @SerialName("daily")
    DAILY,

    @SerialName("weekly")
    WEEKLY,

    @SerialName("monthly")
    MONTHLY,

    @SerialName("yearly")
    YEARLY,
}

@Serializable
enum class RecurrenceWeekday {
    @SerialName("mo")
    MO,

    @SerialName("tu")
    TU,

    @SerialName("we")
    WE,

    @SerialName("th")
    TH,

    @SerialName("fr")
    FR,

    @SerialName("sa")
    SA,

    @SerialName("su")
    SU,
}

/** `RecurrenceRule` (services/ics.rs). `until` and `count` are mutually exclusive. */
@Serializable
data class RecurrenceRule(
    @SerialName("freq") val freq: RecurrenceFreq,
    @SerialName("interval") val interval: Int = 1,
    @SerialName("byWeekday") val byWeekday: List<RecurrenceWeekday> = emptyList(),
    @SerialName("until") val until: String? = null,
    @SerialName("count") val count: Int? = null,
)

/** `CalendarEvent` — `id` is unique per occurrence, `uid` addresses the stored object. */
@Serializable
data class CalendarEvent(
    @SerialName("id") val id: String,
    @SerialName("uid") val uid: String,
    @SerialName("calendarId") val calendarId: String,
    @SerialName("summary") val summary: String = "",
    @SerialName("description") val description: String? = null,
    @SerialName("location") val location: String? = null,
    @SerialName("startAt") val startAt: String,
    @SerialName("endAt") val endAt: String,
    @SerialName("allDay") val allDay: Boolean = false,
    @SerialName("recurrenceId") val recurrenceId: String? = null,
    @SerialName("isRecurring") val isRecurring: Boolean = false,
    @SerialName("isException") val isException: Boolean = false,
    @SerialName("rrule") val rrule: RecurrenceRule? = null,
    @SerialName("seriesStart") val seriesStart: String? = null,
)

@Serializable
data class CalendarEventsResponse(
    @SerialName("from") val from: String,
    @SerialName("to") val to: String,
    @SerialName("calendars") val calendars: List<CalendarListItem> = emptyList(),
    @SerialName("events") val events: List<CalendarEvent> = emptyList(),
)

/**
 * `UpsertEventRequest`. `rrule` has no default on purpose: the editor sends the form
 * rule or an explicit `null`, never "omit" (see SPEC.md, all-day/scope notes).
 */
@Serializable
data class UpsertEventRequest(
    @SerialName("summary") val summary: String,
    @SerialName("description") val description: String? = null,
    @SerialName("location") val location: String? = null,
    @SerialName("startAt") val startAt: String,
    @SerialName("endAt") val endAt: String,
    @SerialName("allDay") val allDay: Boolean,
    @SerialName("rrule") val rrule: RecurrenceRule?,
)

@Serializable
enum class EditScope {
    @SerialName("this")
    THIS,

    @SerialName("following")
    FOLLOWING,

    @SerialName("all")
    ALL,
    ;

    val wire: String
        get() =
            when (this) {
                THIS -> "this"
                FOLLOWING -> "following"
                ALL -> "all"
            }
}

/** `UpdateEventRequest` — the upsert fields flattened plus `scope` / `occurrenceStart`. */
@Serializable
data class UpdateEventRequest(
    @SerialName("summary") val summary: String,
    @SerialName("description") val description: String? = null,
    @SerialName("location") val location: String? = null,
    @SerialName("startAt") val startAt: String,
    @SerialName("endAt") val endAt: String,
    @SerialName("allDay") val allDay: Boolean,
    @SerialName("rrule") val rrule: RecurrenceRule?,
    @SerialName("scope") val scope: EditScope,
    @SerialName("occurrenceStart") val occurrenceStart: String? = null,
) {
    companion object {
        fun from(
            payload: UpsertEventRequest,
            scope: EditScope,
            occurrenceStart: String?,
        ) = UpdateEventRequest(
            summary = payload.summary,
            description = payload.description,
            location = payload.location,
            startAt = payload.startAt,
            endAt = payload.endAt,
            allDay = payload.allDay,
            rrule = payload.rrule,
            scope = scope,
            occurrenceStart = occurrenceStart,
        )
    }
}
