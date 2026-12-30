@testable import Oscar
import XCTest

final class CalendarDatesTests: XCTestCase {
    private let cal = TestSupport.calendar

    func testMonthGridIs42MondayFirstDays() {
        // October 2026 starts on a Thursday → grid starts Monday 28 September.
        let days = CalendarDates.monthGridDays(lux(2026, 10, 15), calendar: cal)
        XCTAssertEqual(days.count, 42)
        XCTAssertEqual(days.first, lux(2026, 9, 28))
        XCTAssertEqual(days.last, lux(2026, 11, 8))
    }

    func testWindowsForBothViews() {
        let anchor = lux(2026, 10, 7)
        let week = CalendarDates.window(for: .week, anchor: anchor, calendar: cal)
        XCTAssertEqual(week.start, lux(2026, 10, 5))
        XCTAssertEqual(week.end, lux(2026, 10, 12))
        let month = CalendarDates.window(for: .month, anchor: anchor, calendar: cal)
        XCTAssertEqual(month.start, lux(2026, 9, 28))
        XCTAssertEqual(month.end, lux(2026, 11, 9))
        XCTAssertTrue(month.contains(anchor))
        XCTAssertFalse(month.contains(month.end))
    }

    func testDateKeyRoundTrips() {
        let day = lux(2026, 3, 29, 15)
        XCTAssertEqual(CalendarDates.dateKey(day, calendar: cal), "2026-03-29")
        XCTAssertEqual(CalendarDates.parseDateKey("2026-03-29", calendar: cal), lux(2026, 3, 29))
        XCTAssertNil(CalendarDates.parseDateKey("2026-3-29", calendar: cal))
        XCTAssertNil(CalendarDates.parseDateKey("2026-02-30", calendar: cal))
    }

    func testNoonAndEndOfDay() {
        let day = lux(2026, 10, 6, 17)
        XCTAssertEqual(CalendarDates.noon(of: day, calendar: cal), lux(2026, 10, 6, 12))
        let end = CalendarDates.endOfDay(of: day, calendar: cal)
        XCTAssertEqual(cal.component(.hour, from: end), 23)
        XCTAssertEqual(cal.component(.minute, from: end), 59)
        XCTAssertEqual(cal.component(.second, from: end), 59)
    }

    func testDayIndexAcrossDstSwitch() {
        // 2026-03-29 is the spring switch in Luxembourg; the week still counts whole days.
        let monday = lux(2026, 3, 23)
        XCTAssertEqual(CalendarDates.dayIndex(of: lux(2026, 3, 29, 23), from: monday, calendar: cal), 6)
        XCTAssertEqual(CalendarDates.dayIndex(of: lux(2026, 3, 22, 23), from: monday, calendar: cal), -1)
    }

    func testAddMonthsReturnsFirstOfMonth() {
        XCTAssertEqual(CalendarDates.addMonths(lux(2026, 1, 31), 1, calendar: cal), lux(2026, 2, 1))
        XCTAssertEqual(CalendarDates.addMonths(lux(2026, 1, 15), -1, calendar: cal), lux(2025, 12, 1))
    }

    func testSpansWholeDayAndEventTimeFormatting() {
        let timed = TestSupport.event("a", start: lux(2026, 10, 6, 9), end: lux(2026, 10, 6, 10))
        XCTAssertFalse(CalendarDates.spansWholeDay(timed, calendar: cal))
        XCTAssertEqual(CalendarDates.formatEventTime(timed, calendar: cal), "09:00 – 10:00")

        let overnight = TestSupport.event("b", start: lux(2026, 10, 6, 22), end: lux(2026, 10, 7, 2))
        XCTAssertTrue(CalendarDates.spansWholeDay(overnight, calendar: cal))
        XCTAssertEqual(CalendarDates.formatEventTime(overnight, calendar: cal), "22:00 – 07.10. 02:00")

        let allDay = TestSupport.event("c", start: lux(2026, 10, 6), end: lux(2026, 10, 9), allDay: true)
        XCTAssertEqual(CalendarDates.formatEventTime(allDay, calendar: cal), "Ganztägig · 3 Tage")
        let oneDay = TestSupport.event("d", start: lux(2026, 10, 6), end: lux(2026, 10, 7), allDay: true)
        XCTAssertEqual(CalendarDates.formatEventTime(oneDay, calendar: cal), "Ganztägig")
    }

    func testRangeTitles() {
        let week = CalendarDates.window(for: .week, anchor: lux(2026, 10, 7), calendar: cal)
        XCTAssertEqual(CalendarDates.formatRangeTitle(week, view: .week, calendar: cal), "05.10. – 11.10.2026")
        let month = CalendarDates.window(for: .month, anchor: lux(2026, 10, 7), calendar: cal)
        XCTAssertEqual(CalendarDates.formatRangeTitle(month, view: .month, calendar: cal), "Oktober 2026")
    }

    func testDefaultSlots() {
        let slot = CalendarDates.defaultSlot(lux(2026, 10, 6, 15), calendar: cal)
        XCTAssertEqual(slot.start, lux(2026, 10, 6, 9))
        XCTAssertEqual(slot.end, lux(2026, 10, 6, 10))
        XCTAssertFalse(slot.allDay)
        let allDay = CalendarDates.allDaySlot(lux(2026, 10, 6, 15), calendar: cal)
        XCTAssertEqual(allDay.start, lux(2026, 10, 6))
        XCTAssertEqual(allDay.end, lux(2026, 10, 7))
        XCTAssertTrue(allDay.allDay)
    }
}
