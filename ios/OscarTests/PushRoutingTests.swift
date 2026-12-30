@testable import Oscar
import XCTest

final class PushRoutingTests: XCTestCase {
    func testInterventionDetailNeedsAlarmId() {
        XCTAssertEqual(
            PushRouting.destination(userInfo: ["targetScreen": "InterventionDetail", "alarmId": "abc"]),
            .interventionDetail(alarmId: "abc")
        )
        XCTAssertEqual(PushRouting.destination(userInfo: ["targetScreen": "InterventionDetail"]), .open)
        XCTAssertEqual(PushRouting.destination(userInfo: ["targetScreen": "InterventionDetail", "alarmId": ""]), .open)
    }

    func testInterventionsTabAndUnknownScreens() {
        XCTAssertEqual(PushRouting.destination(userInfo: ["targetScreen": "Interventions"]), .interventions)
        XCTAssertEqual(PushRouting.destination(userInfo: ["targetScreen": "InternshipRequests"]), .open)
        XCTAssertEqual(PushRouting.destination(userInfo: [:]), .open)
    }

    func testActivitySurveyNeedsActivityId() {
        XCTAssertEqual(
            PushRouting.destination(userInfo: ["targetScreen": "ActivitySurvey", "activityId": "act-1"]),
            .activitySurvey(activityId: "act-1")
        )
        XCTAssertEqual(PushRouting.destination(userInfo: ["targetScreen": "ActivitySurvey"]), .open)
        XCTAssertEqual(PushRouting.destination(userInfo: ["targetScreen": "ActivitySurvey", "activityId": ""]), .open)
        XCTAssertEqual(
            DeepLink.destination(for: .activitySurvey(activityId: "act-1")),
            .activitySurvey(activityId: "act-1")
        )
    }

    func testAlarmResponseNeedsAlarmId() {
        XCTAssertEqual(
            PushRouting.destination(userInfo: ["targetScreen": "AlarmResponse", "alarmId": "al-1"]),
            .alarmResponse(alarmId: "al-1")
        )
        XCTAssertEqual(PushRouting.destination(userInfo: ["targetScreen": "AlarmResponse"]), .open)
        XCTAssertEqual(PushRouting.destination(userInfo: ["targetScreen": "AlarmResponse", "alarmId": ""]), .open)
        XCTAssertEqual(
            DeepLink.destination(for: .alarmResponse(alarmId: "al-1")),
            .alarmResponse(alarmId: "al-1")
        )
    }

    /// An `AlarmResponse` push opens the intervention's detail and asks the overlay to refresh
    /// on top of it. Before sign-in it waits like any other destination.
    @MainActor
    func testAlarmResponsePushOpensDetailAndRefreshesOverlay() throws {
        let router = AppRouter()
        router.handle(notificationUserInfo: ["targetScreen": "AlarmResponse", "alarmId": "al-1"])
        XCTAssertEqual(router.alarmResponseRefreshRequests, 0)
        XCTAssertEqual(router.pendingDestination, .alarmResponse(alarmId: "al-1"))

        router.sessionDidChange(signedIn: true)
        XCTAssertNil(router.pendingDestination)
        XCTAssertEqual(router.alarmResponseRefreshRequests, 1)
        XCTAssertEqual(router.selectedTab, .interventions)
        XCTAssertEqual(router.interventionsPath, [.interventionDetail(alarmId: "al-1")])

        router.selectedTab = .rosters
        router.settingsPresented = true
        router.handle(notificationUserInfo: ["targetScreen": "AlarmResponse", "alarmId": "al-2"])
        XCTAssertEqual(router.alarmResponseRefreshRequests, 2)
        XCTAssertFalse(router.settingsPresented)
        XCTAssertEqual(router.selectedTab, .interventions)
        XCTAssertEqual(router.interventionsPath, [.interventionDetail(alarmId: "al-2")])

        let link = try XCTUnwrap(URL(string: "oscar://alarm-response/al-3"))
        XCTAssertNil(router.handle(url: link))
        XCTAssertEqual(router.alarmResponseRefreshRequests, 3)
        XCTAssertEqual(router.interventionsPath, [.interventionDetail(alarmId: "al-3")])
    }

    /// Where the overlay leads after an answer: the detail for coming, the overview for not coming.
    @MainActor
    func testAnswerDestinations() {
        let router = AppRouter()
        router.sessionDidChange(signedIn: true)
        router.navigate(to: .interventionDetail(alarmId: "al-1"))
        XCTAssertEqual(router.selectedTab, .interventions)
        XCTAssertEqual(router.interventionsPath, [.interventionDetail(alarmId: "al-1")])

        router.overviewPath = [.activitySurvey(activityId: "act-1")]
        router.navigate(to: .overview)
        XCTAssertEqual(router.selectedTab, .overview)
        XCTAssertTrue(router.overviewPath.isEmpty)
    }

    /// With Einsätze off the bar, a push tap still opens the detail: pushed as the Einsätze page
    /// onto the selected tab.
    @MainActor
    func testNavigateWithHiddenInterventionsTabPushesThePage() {
        let router = AppRouter()
        router.setBarTabs([.rosters, .overview, .calendar])
        // Still in the bar, so the selection stays.
        XCTAssertEqual(router.selectedTab, .overview)
        router.sessionDidChange(signedIn: true)

        router.selectedTab = .calendar
        router.navigate(to: .interventionDetail(alarmId: "al-1"))
        XCTAssertEqual(router.selectedTab, .calendar)
        XCTAssertEqual(router.calendarPath, [.page(.interventions), .interventionDetail(alarmId: "al-1")])
        XCTAssertEqual(router.currentPage, .interventions)
        XCTAssertTrue(router.interventionsPath.isEmpty)

        router.navigate(to: .alarmResponse(alarmId: "al-2"))
        XCTAssertEqual(router.alarmResponseRefreshRequests, 1)
        XCTAssertEqual(router.calendarPath, [.page(.interventions), .interventionDetail(alarmId: "al-2")])

        // A bar page from the menu selects its tab at the root.
        router.open(.overview)
        XCTAssertEqual(router.selectedTab, .overview)
        XCTAssertTrue(router.overviewPath.isEmpty)
        // An off-bar page is pushed once.
        router.open(.shifts)
        router.open(.shifts)
        XCTAssertEqual(router.overviewPath, [.page(.shifts)])
        XCTAssertEqual(router.currentPage, .shifts)
    }

    @MainActor
    func testSelectedTabLeavingTheBarSelectsTheFirstTab() {
        let router = AppRouter()
        router.selectedTab = .calendar
        router.setBarTabs([.rosters, .overview])
        XCTAssertEqual(router.selectedTab, .rosters)
        router.setBarTabs([.overview, .rosters])
        XCTAssertEqual(router.selectedTab, .rosters)
    }

    /// `instanceId` tells the servers apart; an old backend sends none and a bad value is none.
    func testInstanceIdParsedFromPayload() {
        let id = UUID()
        XCTAssertEqual(
            PushRouting.instanceId(["instanceId": id.uuidString, "instanceName": "Feuerwehr B", "type": "test"]),
            id
        )
        XCTAssertEqual(PushRouting.instanceId(["instanceId": id.uuidString.lowercased()]), id)
        XCTAssertNil(PushRouting.instanceId(["targetScreen": "Interventions"]))
        XCTAssertNil(PushRouting.instanceId(["instanceId": ""]))
        XCTAssertNil(PushRouting.instanceId(["instanceId": "not-a-uuid"]))
        XCTAssertNil(PushRouting.instanceId([:]))
    }

    func testStringValuesDropsNonStringEntries() {
        let userInfo: [AnyHashable: Any] = [
            "aps": ["alert": ["title": "x"]],
            "type": "intervention_created",
            "targetScreen": "Interventions",
            42: "ignored"
        ]
        XCTAssertEqual(
            PushRouting.stringValues(userInfo),
            ["type": "intervention_created", "targetScreen": "Interventions"]
        )
    }

    func testDeepLinks() throws {
        let verify = try XCTUnwrap(URL(string: "oscar://verify?token=abc123"))
        XCTAssertEqual(DeepLink.parse(verify), .verify(token: "abc123"))
        let detail = try XCTUnwrap(URL(string: "oscar://interventions/42"))
        XCTAssertEqual(DeepLink.parse(detail), .destination(.interventionDetail(alarmId: "42")))
        let roster = try XCTUnwrap(URL(string: "oscar://rosters/unit-1"))
        XCTAssertEqual(DeepLink.parse(roster), .destination(.rosterDetail(unitId: "unit-1")))
        let survey = try XCTUnwrap(URL(string: "oscar://activities/act-1"))
        XCTAssertEqual(DeepLink.parse(survey), .destination(.activitySurvey(activityId: "act-1")))
        let noSurvey = try XCTUnwrap(URL(string: "oscar://activities"))
        XCTAssertNil(DeepLink.parse(noSurvey))
        let response = try XCTUnwrap(URL(string: "oscar://alarm-response/al-1"))
        XCTAssertEqual(DeepLink.parse(response), .destination(.alarmResponse(alarmId: "al-1")))
        let noResponse = try XCTUnwrap(URL(string: "oscar://alarm-response"))
        XCTAssertNil(DeepLink.parse(noResponse))
        let other = try XCTUnwrap(URL(string: "https://example.com/interventions/1"))
        XCTAssertNil(DeepLink.parse(other))
        XCTAssertEqual(DeepLink.destination(for: .open), nil)
        XCTAssertEqual(DeepLink.destination(for: .interventions), .interventions)
    }

    /// The Expo app also registered `oscar://auth/verify`; mails with that form must still sign in.
    func testMagicLinkOnAnyHost() throws {
        let legacy = try XCTUnwrap(URL(string: "oscar://auth/verify?token=t0k"))
        XCTAssertEqual(DeepLink.parse(legacy), .verify(token: "t0k"))
        let empty = try XCTUnwrap(URL(string: "oscar://verify?token="))
        XCTAssertNil(DeepLink.parse(empty))
    }

    /// IDs from links and push payloads become one path segment: no `/`, no `..`, no double encoding.
    func testPathComponentEscapesSegmentBreakers() {
        XCTAssertEqual(APIClient.pathComponent("a b%c/d#e"), "a%20b%25c%2Fd%23e")
        XCTAssertEqual(APIClient.pathComponent(".."), "%2E%2E")
        XCTAssertEqual(APIClient.pathComponent("."), "%2E")
        XCTAssertEqual(APIClient.pathComponent("3f2b8c1e-9a4d-4e7b"), "3f2b8c1e-9a4d-4e7b")
    }
}
