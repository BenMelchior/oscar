package lu.osc.oscar.domain

/**
 * Port of `frontend/src/lib/alarm-permissions.ts`, mirrored in
 * `ios/Oscar/Domain/AlarmPermissions.swift`. There is no shared package across the
 * three clients, so this logic is duplicated by design — **when it changes on one
 * side it must change on all of them.**
 *
 * The old `alarms:read` permission no longer exists: list access is split into
 * `see_own` / `see_all`, and detail access is `alarms:view_details` — or, per alarm, a
 * "coming" / "coming later" answer in its current response round, which the backend reports
 * as `canViewDetails` on list and recent items.
 */
object AlarmPermissions {
    /** May see the intervention list at all — own interventions or every one. */
    fun canViewAlarms(permissions: List<String>?): Boolean {
        if (permissions == null) return false
        return permissions.contains("alarms:see_own") || permissions.contains("alarms:see_all")
    }

    /** May open a detail page, its location and its map. */
    fun canViewAlarmDetails(permissions: List<String>?): Boolean {
        if (permissions == null) return false
        return permissions.contains("alarms:view_details")
    }

    /**
     * May open this list / recent row's detail page: `alarms:view_details`, or the server says
     * so for this alarm (`canViewDetails`). Web: `canOpenIntervention(permissions, item)`.
     */
    fun canOpenIntervention(
        permissions: List<String>?,
        itemCanViewDetails: Boolean?,
    ): Boolean = canViewAlarmDetails(permissions) || itemCanViewDetails == true
}
