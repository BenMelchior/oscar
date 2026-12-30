package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** `KioskIcalEvent` (services/kiosk_ical.rs) as returned by `GET /api/auth/me/calendars`. */
@Serializable
data class OverviewCalendarEvent(
    @SerialName("id") val id: String,
    @SerialName("uid") val uid: String? = null,
    @SerialName("summary") val summary: String = "",
    @SerialName("location") val location: String? = null,
    @SerialName("description") val description: String? = null,
    @SerialName("startAt") val startAt: String,
    @SerialName("endAt") val endAt: String,
    @SerialName("allDay") val allDay: Boolean = false,
)

/** `KioskPublicCalendarFeed`. */
@Serializable
data class OverviewCalendarFeed(
    @SerialName("feedId") val feedId: String,
    @SerialName("name") val name: String = "",
    @SerialName("color") val color: String = "#3b82f6",
    @SerialName("icon") val icon: String = "calendar",
    @SerialName("fetchedAt") val fetchedAt: String? = null,
    @SerialName("events") val events: List<OverviewCalendarEvent> = emptyList(),
)

@Serializable
data class OverviewCalendarSettings(
    @SerialName("calendarWindowMode") val calendarWindowMode: String = "days",
    @SerialName("calendarWindowDays") val calendarWindowDays: Int = 7,
    @SerialName("calendarWindowEvents") val calendarWindowEvents: Int = 20,
)

@Serializable
data class OverviewCalendarsPayload(
    @SerialName("calendars") val calendars: List<OverviewCalendarFeed> = emptyList(),
    @SerialName("settings") val settings: OverviewCalendarSettings = OverviewCalendarSettings(),
)
