@testable import Oscar
import XCTest

final class OverviewDashboardTests: XCTestCase {
    func testNormalizeDropsUnknownAndAppendsMissing() {
        let raw = [
            RawDashboardWidget(id: "rosters", visible: false),
            RawDashboardWidget(id: "bogus", visible: true),
            RawDashboardWidget(id: "rosters", visible: true),
            RawDashboardWidget(id: "calendar", visible: nil)
        ]
        let widgets = OverviewDashboard.normalize(raw)
        XCTAssertEqual(
            widgets.map(\.id),
            [.rosters, .calendar, .currentShift, .interventionStats, .recentInterventions, .activitySurveys]
        )
        XCTAssertEqual(widgets[0].visible, false)
        XCTAssertEqual(widgets[1].visible, true)
    }

    func testNormalizeNilYieldsDefaults() {
        XCTAssertEqual(OverviewDashboard.normalize(nil), OverviewDashboard.defaultWidgets())
        XCTAssertEqual(OverviewDashboard.defaultWidgets().map(\.id), OverviewDashboard.widgetOrder)
    }

    func testMoveAndSetVisible() {
        let widgets = OverviewDashboard.defaultWidgets()
        let moved = OverviewDashboard.move(widgets, from: 0, to: 2)
        XCTAssertEqual(
            moved.map(\.id),
            [.calendar, .interventionStats, .currentShift, .recentInterventions, .rosters, .activitySurveys]
        )
        XCTAssertEqual(OverviewDashboard.move(widgets, from: 0, to: 9), widgets)
        let hidden = OverviewDashboard.setVisible(widgets, id: .activitySurveys, visible: false)
        XCTAssertEqual(hidden.last?.visible, false)
    }

    func testVisibleWidgetsRespectPermissions() {
        let all = OverviewDashboard.defaultWidgets()
        let none = OverviewDashboard.visibleWidgets(all, canReadCalendars: false, canReadAlarms: false)
        XCTAssertEqual(none.map(\.id), [.currentShift, .rosters, .activitySurveys])
        let calendarsOnly = OverviewDashboard.visibleWidgets(all, canReadCalendars: true, canReadAlarms: false)
        XCTAssertEqual(calendarsOnly.map(\.id), [.currentShift, .calendar, .rosters, .activitySurveys])
    }

    func testRecentInterventionsTitleClamps() {
        XCTAssertEqual(OverviewDashboard.recentInterventionsTitle(hours: 2), "Letzte Einsätze (2 Std.)")
        XCTAssertEqual(OverviewDashboard.recentInterventionsTitle(hours: 99), "Letzte Einsätze (48 Std.)")
        XCTAssertEqual(OverviewDashboard.recentInterventionsTitle(hours: 0), "Letzte Einsätze (1 Std.)")
    }

    func testClampWithDefault() {
        let range = OverviewDashboard.calendarWindowDaysRange
        XCTAssertEqual(OverviewDashboard.clamp(nil, to: range, default: 7), 7)
        XCTAssertEqual(OverviewDashboard.clamp(0, to: range, default: 7), 7)
        XCTAssertEqual(OverviewDashboard.clamp(45, to: range, default: 7), 30)
        XCTAssertEqual(OverviewDashboard.clamp(3, to: range, default: 7), 3)
    }

    // MARK: - Offene Umfragen time line

    private var luxembourg: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/Luxembourg") ?? .current
        return calendar
    }

    func testActivityTimeRangeOnOneDayShowsOnlyTheEndTime() throws {
        let start = try XCTUnwrap(ISO8601DateFormatter().date(from: "2026-10-23T17:00:00Z"))
        let end = try XCTUnwrap(ISO8601DateFormatter().date(from: "2026-10-23T19:00:00Z"))
        XCTAssertEqual(
            Formatters.activityTimeRange(start, end, calendar: luxembourg),
            "Fr, 23.10.2026 19:00 – 21:00"
        )
    }

    func testActivityTimeRangeAcrossDaysShowsBothTimestamps() throws {
        let start = try XCTUnwrap(ISO8601DateFormatter().date(from: "2026-10-23T17:00:00Z"))
        let end = try XCTUnwrap(ISO8601DateFormatter().date(from: "2026-10-24T07:00:00Z"))
        XCTAssertEqual(
            Formatters.activityTimeRange(start, end, calendar: luxembourg),
            "Fr, 23.10.2026 19:00 – Sa, 24.10.2026 09:00"
        )
    }
}
