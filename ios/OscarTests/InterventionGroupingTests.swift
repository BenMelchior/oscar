@testable import Oscar
import XCTest

final class InterventionGroupingTests: XCTestCase {
    private func item(_ id: String, _ date: Date?) -> InterventionListItem {
        InterventionListItem(
            id: id,
            incidentNumber: "2026-\(id)",
            alarmDatetime: date,
            keyword: nil,
            targetLocality: nil,
            resourceCalled: nil
        )
    }

    func testPageSizeAndHasMore() {
        XCTAssertEqual(InterventionGrouping.pageSize, 25)
        XCTAssertTrue(InterventionGrouping.hasMore(loaded: 25, total: 26))
        XCTAssertFalse(InterventionGrouping.hasMore(loaded: 26, total: 26))
    }

    func testDedupeKeepsFirstOccurrence() {
        let items = [item("a", nil), item("b", nil), item("a", nil)]
        XCTAssertEqual(InterventionGrouping.dedupe(items).map(\.id), ["a", "b"])
    }

    func testDayKeyIsUtc() {
        // 23:30 Luxembourg summer time is 21:30 UTC the same day; 01:30 is 23:30 UTC the day before.
        XCTAssertEqual(InterventionGrouping.dayKey(for: lux(2026, 10, 6, 23, 30)), "2026-10-06")
        XCTAssertEqual(InterventionGrouping.dayKey(for: lux(2026, 10, 7, 1, 30)), "2026-10-06")
        XCTAssertEqual(InterventionGrouping.dayKey(for: nil), "unknown")
    }

    func testSectionsSortDescendingWithUnknownLast() {
        let items = [
            item("old", lux(2026, 10, 5, 10)),
            item("none", nil),
            item("new", lux(2026, 10, 6, 10)),
            item("new2", lux(2026, 10, 6, 8))
        ]
        let sections = InterventionGrouping.sections(items, calendar: TestSupport.calendar)
        XCTAssertEqual(sections.map(\.dateKey), ["2026-10-06", "2026-10-05", "unknown"])
        XCTAssertEqual(sections[0].items.map(\.id), ["new", "new2"])
        XCTAssertEqual(sections[2].title, "Ohne Datum")
        XCTAssertEqual(sections[1].title, "Montag, 05.10.2026")
    }
}
