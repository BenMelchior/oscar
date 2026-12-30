@testable import Oscar
import XCTest

@MainActor
final class RosterDetailModelTests: XCTestCase {
    private let cal = TestSupport.calendar

    private func model(now: Date = lux(2026, 10, 27, 10)) -> RosterDetailModel {
        RosterDetailModel(unitId: "u1", focusOnCurrent: false, client: TestSupport.client, calendar: cal, now: now)
    }

    func testSelectDayAcrossWeekBoundaryMovesWeek() {
        let model = model()
        XCTAssertEqual(model.weekStart, lux(2026, 10, 26))
        XCTAssertEqual(model.selectedPage, 730)

        model.select(day: lux(2026, 11, 2)) // next Monday
        XCTAssertEqual(model.weekStart, lux(2026, 11, 2))
        model.select(day: lux(2026, 11, 1)) // back to Sunday
        XCTAssertEqual(model.weekStart, lux(2026, 10, 26))
    }

    func testSelectPageMapsToDay() {
        let model = model()
        model.select(page: 736)
        XCTAssertEqual(model.selectedDay, lux(2026, 11, 2))
        XCTAssertEqual(model.weekStart, lux(2026, 11, 2))
        XCTAssertEqual(model.selectedPage, 736)
        model.select(page: 0)
        XCTAssertEqual(model.selectedDay, lux(2024, 10, 27))
    }

    func testWeekChevronsClampAtPagerEnd() {
        let now = lux(2026, 10, 27, 10)
        let model = model(now: now)
        // Last pager day is Thu 2028-10-26; its week starts Mon 2028-10-23.
        model.select(day: lux(2028, 10, 20))
        XCTAssertTrue(model.canGoToNextWeek)
        model.goToNextWeek(now: now)
        XCTAssertEqual(model.weekStart, lux(2028, 10, 23))
        XCTAssertEqual(model.selectedDay, lux(2028, 10, 23))
        XCTAssertFalse(model.canGoToNextWeek)
        XCTAssertFalse(model.isInPagerRange(lux(2028, 10, 27)))

        // First pager day is Sun 2024-10-27; going back into its week clamps to that Sunday.
        model.select(day: lux(2024, 10, 28))
        XCTAssertTrue(model.canGoToPreviousWeek)
        model.goToPreviousWeek(now: now)
        XCTAssertEqual(model.selectedDay, lux(2024, 10, 27))
        XCTAssertEqual(model.weekStart, lux(2024, 10, 21))
        XCTAssertFalse(model.canGoToPreviousWeek)
    }

    func testWeekChevronsPickTodayInItsWeek() {
        let now = lux(2026, 10, 27, 10)
        let model = model(now: now)
        model.goToNextWeek(now: now)
        XCTAssertEqual(model.selectedDay, lux(2026, 11, 2))
        model.goToPreviousWeek(now: now)
        XCTAssertEqual(model.selectedDay, now)
        XCTAssertEqual(model.selectedPage, 730)
    }

    // MARK: - Day carried over from the roster switcher

    private func roster(_ shifts: [RosterShift]) -> Loadable<UnitRosterResponse> {
        .loaded(UnitRosterResponse(
            unit: RosterUnitSummary(id: "u1", name: "RTW 1", entityName: "CIS", vehicleName: nil, rosterType: nil),
            shifts: shifts
        ))
    }

    private func switched(to initialDay: Date, now: Date) -> RosterDetailModel {
        RosterDetailModel(
            unitId: "u1",
            focusOnCurrent: true,
            initialDay: initialDay,
            client: TestSupport.client,
            calendar: cal,
            now: now
        )
    }

    func testInitialDayTodayFocusesRunningShift() {
        let now = lux(2026, 10, 27, 10)
        let model = switched(to: lux(2026, 10, 27, 15), now: now)
        model.show(roster([TestSupport.shift("s1", start: lux(2026, 10, 27, 6), end: lux(2026, 10, 27, 18))]), now: now)
        XCTAssertEqual(model.selectedDay, lux(2026, 10, 27))
        XCTAssertTrue(model.pendingScrollToActive)
    }

    func testInitialDayInThePastSelectsItWithoutScroll() {
        let now = lux(2026, 10, 27, 10)
        let model = switched(to: lux(2026, 10, 24, 9), now: now)
        model.show(roster([TestSupport.shift("s1", start: lux(2026, 10, 27, 6), end: lux(2026, 10, 27, 18))]), now: now)
        XCTAssertTrue(TestSupport.calendar.isDate(model.selectedDay, inSameDayAs: lux(2026, 10, 24)))
        XCTAssertEqual(model.weekStart, lux(2026, 10, 19))
        XCTAssertFalse(model.pendingScrollToActive)
    }

    func testInitialDayOutsideThePagerIsClamped() {
        let now = lux(2026, 10, 27, 10)
        let model = switched(to: lux(2030, 1, 1), now: now)
        model.show(roster([]), now: now)
        XCTAssertEqual(model.selectedDay, lux(2028, 10, 26))
        XCTAssertFalse(model.pendingScrollToActive)
    }

    func testSiblingsKeepOnlyTheSameOrganisation() {
        func unit(_ id: String, _ entity: String) -> RosterUnit {
            RosterUnit(
                id: id, name: id, entityName: entity, vehicleName: nil, rosterType: nil, currentShiftStatus: nil
            )
        }
        let units = [unit("a", "CIS"), unit("b", "Other"), unit("c", "CIS")]
        XCTAssertEqual(RosterDetailModel.siblings(of: "CIS", in: units).map(\.id), ["a", "c"])
    }
}
