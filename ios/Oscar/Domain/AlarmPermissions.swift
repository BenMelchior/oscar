import Foundation

/// Port of `frontend/src/lib/alarm-permissions.ts`, mirrored in
/// `android/…/domain/AlarmPermissions.kt`. There is no shared package across the
/// three clients, so this logic is duplicated by design — **when it changes on
/// one side it must change on all of them.**
///
/// The old `alarms:read` permission no longer exists: list access is split into
/// `see_own` / `see_all`, and detail access is `alarms:view_details`.
enum AlarmPermissions {
    /// May see the intervention list at all — either only interventions whose
    /// called roster they were on (`see_own`), or every intervention (`see_all`).
    static func canViewAlarms(_ permissions: [String]?) -> Bool {
        guard let permissions else { return false }
        return permissions.contains("alarms:see_own") || permissions.contains("alarms:see_all")
    }

    /// May open a detail page, its location and its map.
    static func canViewAlarmDetails(_ permissions: [String]?) -> Bool {
        guard let permissions else { return false }
        return permissions.contains("alarms:view_details")
    }

    /// Whether a list/recent row links to the detail page: `alarms:view_details`, or the
    /// backend's per-alarm `canViewDetails` (the caller answered "coming" / "coming later" in
    /// the current response round). `canOpenIntervention` in the web client.
    static func canOpenIntervention(_ permissions: [String]?, item: some InterventionDetailAccess) -> Bool {
        canViewAlarmDetails(permissions) || item.canViewDetails
    }
}
