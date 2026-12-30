package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// ---------------------------------------------------------------------------
// THE SNAKE_CASE ISLAND — services/roster.rs carries no serde rename attribute.
// ---------------------------------------------------------------------------

/** `UnitListItem` from `GET /api/rosters`. */
@Serializable
data class RosterUnit(
    @SerialName("id") val id: String,
    @SerialName("name") val name: String,
    @SerialName("entity_name") val entityName: String? = null,
    @SerialName("vehicle_name") val vehicleName: String? = null,
    @SerialName("roster_type") val rosterType: String? = null,
    @SerialName("current_shift_status") val currentShiftStatus: String? = null,
)

/** `UnitRosterUnit` — the unit header of a roster or shift item. */
@Serializable
data class UnitRosterUnit(
    @SerialName("id") val id: String,
    @SerialName("name") val name: String,
    @SerialName("entity_name") val entityName: String? = null,
    @SerialName("vehicle_name") val vehicleName: String? = null,
    @SerialName("roster_type") val rosterType: String? = null,
)

/** `RosterShiftResponse`. */
@Serializable
data class RosterShift(
    @SerialName("id") val id: String,
    @SerialName("start_at") val startAt: String,
    @SerialName("end_at") val endAt: String,
    @SerialName("status") val status: String,
    @SerialName("assignments") val assignments: List<RosterAssignment> = emptyList(),
)

/** `RosterAssignmentResponse`. */
@Serializable
data class RosterAssignment(
    @SerialName("position_name") val positionName: String,
    @SerialName("position_order") val positionOrder: Int = 0,
    @SerialName("user_id") val userId: String? = null,
    @SerialName("user_handle") val userHandle: String? = null,
    @SerialName("user_display_name") val userDisplayName: String = "",
    @SerialName("as_professional") val asProfessional: Boolean? = null,
    @SerialName("is_barracked") val isBarracked: Boolean? = null,
)

/** One row of `GET /api/rosters/me/shifts` and the body of `GET /api/rosters/me/current`. */
@Serializable
data class ShiftListItem(
    @SerialName("unit") val unit: UnitRosterUnit,
    @SerialName("shift") val shift: RosterShift,
)

/** `UnitRosterResponse` — `last_intervention` is ignored. */
@Serializable
data class UnitRoster(
    @SerialName("unit") val unit: UnitRosterUnit,
    @SerialName("shifts") val shifts: List<RosterShift> = emptyList(),
)
