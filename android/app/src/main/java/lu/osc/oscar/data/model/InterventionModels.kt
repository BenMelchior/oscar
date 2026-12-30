package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// Alarms are camelCase (`rename_all = "camelCase"` in services/alarm.rs), except for
// `calledShift` and `calledShifts[].shift`, which are RosterShiftResponses and therefore
// snake_case inside.

/** `AlarmListItem` — only the columns the list renders; the rest is ignored. */
@Serializable
data class InterventionListItem(
    @SerialName("id") val id: String,
    @SerialName("incidentNumber") val incidentNumber: String,
    @SerialName("alarmDatetime") val alarmDatetime: String? = null,
    @SerialName("keyword") val keyword: String? = null,
    @SerialName("targetLocality") val targetLocality: String? = null,
    @SerialName("resourceCalled") val resourceCalled: String? = null,
    /** Server-side `alarms:view_details` or a "coming" answer; see `AlarmPermissions.canOpenIntervention`. */
    @SerialName("canViewDetails") val canViewDetails: Boolean = false,
)

/** `AlarmSearchResponse` from `GET /api/alarms` — the array key is `alarms`. */
@Serializable
data class InterventionSearchResponse(
    @SerialName("alarms") val alarms: List<InterventionListItem> = emptyList(),
    @SerialName("total") val total: Int = 0,
)

/** `CalledShiftResponse` — one roster an alarm called, labelled with its unit. */
@Serializable
data class CalledShift(
    @SerialName("unitId") val unitId: String = "",
    @SerialName("unitName") val unitName: String = "",
    @SerialName("shift") val shift: RosterShift,
)

/** `AlarmDetailResponse` — `AlarmDetail` flattened plus the called shifts. */
@Serializable
data class InterventionDetail(
    @SerialName("id") val id: String,
    @SerialName("incidentNumber") val incidentNumber: String,
    @SerialName("keyword") val keyword: String? = null,
    @SerialName("description") val description: String? = null,
    @SerialName("targetStreet") val targetStreet: String? = null,
    @SerialName("targetLocality") val targetLocality: String? = null,
    @SerialName("targetMunicipality") val targetMunicipality: String? = null,
    @SerialName("targetRegion") val targetRegion: String? = null,
    @SerialName("latitude") val latitude: Double? = null,
    @SerialName("longitude") val longitude: Double? = null,
    @SerialName("resourceCalled") val resourceCalled: String? = null,
    @SerialName("alarmDatetime") val alarmDatetime: String? = null,
    /** Retention period over: patient, street, coordinates etc. are removed or about to be. */
    @SerialName("detailsExpired") val detailsExpired: Boolean = false,
    /** `calledShifts[0].shift`, kept by the backend for old app builds. */
    @SerialName("calledShift") val calledShift: RosterShift? = null,
    /** Every called unit with a shift at the alarm time, the linked shift first. */
    @SerialName("calledShifts") val calledShifts: List<CalledShift> = emptyList(),
) {
    /**
     * The rosters to show: [calledShifts], or [calledShift] alone without a unit name from a
     * backend that predates `calledShifts` (a current backend sends neither when none matched).
     */
    val shownCalledShifts: List<CalledShift>
        get() = calledShifts.ifEmpty { listOfNotNull(calledShift?.let { CalledShift(shift = it) }) }
}

/**
 * Coordinates come from `GET /api/alarms/{id}/location`. The app never geocodes:
 * intervention addresses are incident data and the backend is the only client of
 * the geocoding provider.
 */
@Serializable
data class InterventionLocation(
    @SerialName("latitude") val latitude: Double? = null,
    @SerialName("longitude") val longitude: Double? = null,
)

@Serializable
data class RecentInterventionItem(
    @SerialName("id") val id: String,
    @SerialName("incidentNumber") val incidentNumber: String,
    @SerialName("keyword") val keyword: String? = null,
    @SerialName("resourceCalled") val resourceCalled: String? = null,
    @SerialName("alarmDatetime") val alarmDatetime: String? = null,
    /** Same rule as [InterventionListItem.canViewDetails]. */
    @SerialName("canViewDetails") val canViewDetails: Boolean = false,
)

@Serializable
data class RecentInterventionsResponse(
    @SerialName("interventions") val interventions: List<RecentInterventionItem> = emptyList(),
)

@Serializable
data class InterventionStats(
    @SerialName("today") val today: Int = 0,
    @SerialName("thisWeek") val thisWeek: Int = 0,
    @SerialName("thisMonth") val thisMonth: Int = 0,
)

@Serializable
data class InterventionStatsByUnitItem(
    @SerialName("unitId") val unitId: String,
    @SerialName("unitName") val unitName: String,
    @SerialName("entityName") val entityName: String? = null,
    @SerialName("count") val count: Int = 0,
)

@Serializable
data class InterventionStatsByUnitResponse(
    @SerialName("period") val period: String,
    @SerialName("total") val total: Int = 0,
    @SerialName("units") val units: List<InterventionStatsByUnitItem> = emptyList(),
)
