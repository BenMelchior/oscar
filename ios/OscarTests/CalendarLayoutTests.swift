@testable import Oscar
import XCTest

final class CalendarLayoutTests: XCTestCase {
    private let cal = TestSupport.calendar
    private let monday = lux(2026, 10, 5)

    private var week: [Date] {
        CalendarDates.weekDays(from: monday, calendar: cal)
    }

    func testMonthCellsPlaceMultiDayEventsInEveryCoveredDay() {
        let threeDays = TestSupport.event("a", start: lux(2026, 10, 6), end: lux(2026, 10, 9), allDay: true)
        let timed = TestSupport.event("b", start: lux(2026, 10, 6, 9), end: lux(2026, 10, 6, 10))
        let cells = CalendarLayout.monthCells([timed, threeDays], days: week, calendar: cal)
        XCTAssertEqual(cells.count, 7)
        XCTAssertEqual(cells[1].map(\.id), ["a", "b"], "whole-day events sort first")
        XCTAssertEqual(cells[2].map(\.id), ["a"])
        XCTAssertEqual(cells[3].map(\.id), ["a"])
        XCTAssertTrue(cells[4].isEmpty, "exclusive end: 9 October is not covered")
    }

    func testMonthCellsSortByStartThenTitle() {
        let late = TestSupport.event("late", summary: "B", start: lux(2026, 10, 6, 14), end: lux(2026, 10, 6, 15))
        let earlyB = TestSupport.event("eb", summary: "B", start: lux(2026, 10, 6, 9), end: lux(2026, 10, 6, 10))
        let earlyA = TestSupport.event("ea", summary: "A", start: lux(2026, 10, 6, 9), end: lux(2026, 10, 6, 10))
        let cells = CalendarLayout.dayLists([late, earlyB, earlyA], days: week, calendar: cal)
        XCTAssertEqual(cells[1].map(\.id), ["ea", "eb", "late"])
    }

    func testEventsOutsideGridAreClipped() {
        let before = TestSupport.event("x", start: lux(2026, 10, 3), end: lux(2026, 10, 7), allDay: true)
        let cells = CalendarLayout.monthCells([before], days: week, calendar: cal)
        XCTAssertEqual(cells[0].map(\.id), ["x"])
        XCTAssertEqual(cells[1].map(\.id), ["x"])
        XCTAssertTrue(cells[2].isEmpty)
    }

    func testSplitWeekEventsAssignsLanesAndSegments() {
        let spanA = TestSupport.event("a", start: lux(2026, 10, 5), end: lux(2026, 10, 8), allDay: true)
        let spanB = TestSupport.event("b", start: lux(2026, 10, 6), end: lux(2026, 10, 7), allDay: true)
        let spanC = TestSupport.event("c", start: lux(2026, 10, 9), end: lux(2026, 10, 10), allDay: true)
        let timed = TestSupport.event("t", start: lux(2026, 10, 7, 9, 30), end: lux(2026, 10, 7, 9, 35))
        let outside = TestSupport.event("o", start: lux(2026, 10, 13, 9), end: lux(2026, 10, 13, 10))
        let events = [timed, spanB, spanA, spanC, outside]
        let split = CalendarLayout.splitWeekEvents(events, weekStart: monday, calendar: cal)

        XCTAssertEqual(split.allDay.map(\.event.id), ["a", "b", "c"])
        XCTAssertEqual(split.allDay.map(\.lane), [0, 1, 0], "c reuses lane 0 after a ended")
        XCTAssertEqual(split.allDay[0].fromDay, 0)
        XCTAssertEqual(split.allDay[0].toDay, 2)

        XCTAssertEqual(split.timed.count, 1)
        XCTAssertEqual(split.timed[0].dayIndex, 2)
        XCTAssertEqual(split.timed[0].startMinute, 570)
        XCTAssertEqual(split.timed[0].endMinute, 585, "a 5-minute event is stretched to 15 minutes")
    }
}
