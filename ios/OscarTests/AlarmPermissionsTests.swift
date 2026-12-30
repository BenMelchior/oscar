import XCTest
@testable import Oscar

/// These cases are the contract shared with `frontend/src/lib/alarm-permissions.ts`
/// and `android/…/domain/AlarmPermissionsTest.kt`. If a case here changes, the other
/// clients change with it.
final class AlarmPermissionsTests: XCTestCase {
    func testNilPermissionsDenyEverything() {
        XCTAssertFalse(AlarmPermissions.canViewAlarms(nil))
        XCTAssertFalse(AlarmPermissions.canViewAlarmDetails(nil))
    }

    func testSeeOwnGrantsListAccess() {
        XCTAssertTrue(AlarmPermissions.canViewAlarms(["alarms:see_own"]))
    }

    func testSeeAllGrantsListAccess() {
        XCTAssertTrue(AlarmPermissions.canViewAlarms(["alarms:see_all"]))
    }

    /// The removed `alarms:read` permission must not grant anything.
    func testLegacyReadPermissionGrantsNothing() {
        XCTAssertFalse(AlarmPermissions.canViewAlarms(["alarms:read"]))
        XCTAssertFalse(AlarmPermissions.canViewAlarmDetails(["alarms:read"]))
    }

    func testDetailsRequireViewDetails() {
        XCTAssertFalse(AlarmPermissions.canViewAlarmDetails(["alarms:see_all"]))
        XCTAssertTrue(AlarmPermissions.canViewAlarmDetails(["alarms:view_details"]))
    }

    /// `canOpenIntervention`: the permission, or the row's own `canViewDetails` from the backend.
    func testOpenInterventionNeedsViewDetailsOrRowAccess() {
        let locked = row(canViewDetails: false)
        let answered = row(canViewDetails: true)
        XCTAssertFalse(AlarmPermissions.canOpenIntervention(nil, item: locked))
        XCTAssertFalse(AlarmPermissions.canOpenIntervention(["alarms:see_all"], item: locked))
        XCTAssertTrue(AlarmPermissions.canOpenIntervention(["alarms:view_details"], item: locked))
        XCTAssertTrue(AlarmPermissions.canOpenIntervention(nil, item: answered))
        XCTAssertTrue(AlarmPermissions.canOpenIntervention(["alarms:see_own"], item: answered))
    }

    private func row(canViewDetails: Bool) -> InterventionListItem {
        InterventionListItem(
            id: "a1",
            incidentNumber: "2026-0001",
            alarmDatetime: nil,
            keyword: nil,
            targetLocality: nil,
            resourceCalled: nil,
            canViewDetails: canViewDetails
        )
    }
}
