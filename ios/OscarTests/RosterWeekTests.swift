@testable import Oscar
import XCTest

final class RosterWeekTests: XCTestCase {
    private let cal = TestSupport.calendar

    func testMondayOfWeekHandlesSundayAndMidweek() {
        // 2026-10-04 is a Sunday, 2026-10-07 a Wednesday.
        XCTAssertEqual(RosterWeek.mondayOfWeek(lux(2026, 10, 4, 15), calendar: cal), lux(2026, 9, 28))
        XCTAssertEqual(RosterWeek.mondayOfWeek(lux(2026, 10, 7, 9), calendar: cal), lux(2026, 10, 5))
        XCTAssertEqual(RosterWeek.mondayOfWeek(lux(2026, 10, 5), calendar: cal), lux(2026, 10, 5))
    }

    func testWeekDatesAndDayNames() {
        let dates = RosterWeek.weekDates(from: lux(2026, 10, 5), calendar: cal)
        XCTAssertEqual(dates.count, 7)
        XCTAssertEqual(dates.last, lux(2026, 10, 11))
        XCTAssertEqual(dates.map { RosterWeek.dayNames[RosterWeek.dayNameIndex($0, calendar: cal)] },
                       ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"])
    }

    func testFindCurrentShiftIsInclusive() {
        let shift = TestSupport.shift("a", start: lux(2026, 10, 6, 8), end: lux(2026, 10, 6, 20))
        XCTAssertEqual(RosterWeek.findCurrentShift([shift], at: lux(2026, 10, 6, 20))?.id, "a")
        XCTAssertNil(RosterWeek.findCurrentShift([shift], at: lux(2026, 10, 6, 20, 1)))
    }

    func testShiftOverlapsDayAndWeek() {
        let night = TestSupport.shift("n", start: lux(2026, 10, 6, 20), end: lux(2026, 10, 7, 8))
        XCTAssertTrue(RosterWeek.shiftOverlapsDay(night, day: lux(2026, 10, 6), calendar: cal))
        XCTAssertTrue(RosterWeek.shiftOverlapsDay(night, day: lux(2026, 10, 7), calendar: cal))
        XCTAssertFalse(RosterWeek.shiftOverlapsDay(night, day: lux(2026, 10, 8), calendar: cal))

        let monday = lux(2026, 10, 5)
        let weekEnd = RosterWeek.weekEnd(from: monday, calendar: cal)
        XCTAssertTrue(RosterWeek.shiftOverlapsWeek(night, weekStart: monday, weekEnd: weekEnd))
        let nextWeek = TestSupport.shift("x", start: lux(2026, 10, 12, 8), end: lux(2026, 10, 12, 20))
        XCTAssertFalse(RosterWeek.shiftOverlapsWeek(nextWeek, weekStart: monday, weekEnd: weekEnd))
    }

    func testFocusDayPrefersTodayForRunningShift() {
        let night = TestSupport.shift("n", start: lux(2026, 10, 6, 20), end: lux(2026, 10, 7, 8))
        let now = lux(2026, 10, 7, 2)
        XCTAssertEqual(RosterWeek.focusDay(for: night, at: now, calendar: cal), lux(2026, 10, 7))
        let later = lux(2026, 10, 9, 2)
        XCTAssertEqual(RosterWeek.focusDay(for: night, at: later, calendar: cal), night.startAt)
    }

    // MARK: Day pager

    func testPagerPageCount() {
        XCTAssertEqual(RosterWeek.pagerPageCount(), 1461)
    }

    func testPageAndDayRoundTrip() {
        let anchor = lux(2026, 10, 27)
        XCTAssertEqual(RosterWeek.page(for: lux(2026, 10, 27, 15), anchor: anchor, calendar: cal), 730)
        XCTAssertEqual(RosterWeek.page(for: lux(2026, 10, 28), anchor: anchor, calendar: cal), 731)
        XCTAssertEqual(RosterWeek.day(forPage: 729, anchor: anchor, calendar: cal), lux(2026, 10, 26))
        for page in [0, 1, 365, 730, 1000, 1460] {
            let day = RosterWeek.day(forPage: page, anchor: anchor, calendar: cal)
            XCTAssertEqual(RosterWeek.page(for: day, anchor: anchor, calendar: cal), page)
        }
    }

    func testPagerClampsAtBothEnds() {
        let anchor = lux(2026, 10, 27)
        let first = RosterWeek.day(forPage: 0, anchor: anchor, calendar: cal)
        let last = RosterWeek.day(forPage: 1460, anchor: anchor, calendar: cal)
        XCTAssertEqual(first, lux(2024, 10, 27))
        XCTAssertEqual(last, lux(2028, 10, 26))

        XCTAssertEqual(RosterWeek.page(for: lux(2020, 1, 1), anchor: anchor, calendar: cal), 0)
        XCTAssertEqual(RosterWeek.page(for: lux(2030, 1, 1), anchor: anchor, calendar: cal), 1460)
        XCTAssertEqual(RosterWeek.clampToPager(lux(2020, 1, 1), anchor: anchor, calendar: cal), first)
        XCTAssertEqual(RosterWeek.clampToPager(lux(2030, 1, 1), anchor: anchor, calendar: cal), last)
        // Inside the range the day (time included) is kept as is.
        let lastEvening = lux(2028, 10, 26, 18)
        XCTAssertEqual(RosterWeek.clampToPager(lastEvening, anchor: anchor, calendar: cal), lastEvening)
        XCTAssertFalse(RosterWeek.isInPager(lux(2028, 10, 27), anchor: anchor, calendar: cal))
        XCTAssertFalse(RosterWeek.isInPager(lux(2024, 10, 26, 23), anchor: anchor, calendar: cal))
        XCTAssertTrue(RosterWeek.isInPager(lux(2024, 10, 27), anchor: anchor, calendar: cal))
    }

    func testPagerIsDSTSafeInBerlin() {
        var berlin = Calendar(identifier: .gregorian)
        berlin.timeZone = TimeZone(identifier: "Europe/Berlin") ?? .current
        func date(_ year: Int, _ month: Int, _ day: Int, _ hour: Int = 0) -> Date {
            berlin.date(from: DateComponents(year: year, month: month, day: day, hour: hour)) ?? .distantPast
        }
        // 2026-10-25 (fall back, 25 h) and 2027-03-28 (spring forward, 23 h).
        let anchor = date(2026, 10, 24)
        XCTAssertEqual(RosterWeek.page(for: date(2026, 10, 25, 23), anchor: anchor, calendar: berlin), 731)
        XCTAssertEqual(RosterWeek.page(for: date(2026, 10, 26), anchor: anchor, calendar: berlin), 732)
        XCTAssertEqual(RosterWeek.day(forPage: 732, anchor: anchor, calendar: berlin), date(2026, 10, 26))

        let spring = date(2027, 3, 27)
        XCTAssertEqual(RosterWeek.page(for: date(2027, 3, 28, 23), anchor: spring, calendar: berlin), 731)
        XCTAssertEqual(RosterWeek.day(forPage: 731, anchor: spring, calendar: berlin), date(2027, 3, 28))
        XCTAssertEqual(RosterWeek.day(forPage: 732, anchor: spring, calendar: berlin), date(2027, 3, 29))
    }
}
