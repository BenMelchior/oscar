@testable import Oscar
import XCTest

final class RecurrenceTests: XCTestCase {
    private let cal = TestSupport.calendar

    func testWeekdayOf() {
        XCTAssertEqual(Recurrence.weekdayOf(lux(2026, 10, 5), calendar: cal), .mo)
        XCTAssertEqual(Recurrence.weekdayOf(lux(2026, 10, 11), calendar: cal), .su)
    }

    func testDefaultRuleWeeklyUsesStartWeekday() {
        let rule = Recurrence.defaultRule(.weekly, start: lux(2026, 10, 7), calendar: cal)
        XCTAssertEqual(rule.byWeekday, [.we])
        XCTAssertEqual(rule.interval, 1)
        XCTAssertEqual(Recurrence.defaultRule(.daily, start: lux(2026, 10, 7), calendar: cal).byWeekday, [])
    }

    func testDescribeWeeklyWithUntil() {
        let rule = RecurrenceRule(freq: .weekly, interval: 2, byWeekday: [.mo, .we], until: lux(2026, 12, 31, 23, 59))
        XCTAssertEqual(
            Recurrence.describe(rule, start: lux(2026, 10, 5), calendar: cal),
            "Alle 2 Wochen am Mo, Mi · bis 31.12.2026"
        )
    }

    func testDescribeSimpleFrequenciesAndCount() {
        let start = lux(2026, 10, 5, 9)
        XCTAssertEqual(Recurrence.describe(RecurrenceRule(freq: .daily), start: start, calendar: cal), "Täglich")
        XCTAssertEqual(
            Recurrence.describe(RecurrenceRule(freq: .weekly), start: start, calendar: cal),
            "Wöchentlich am Mo"
        )
        XCTAssertEqual(
            Recurrence.describe(RecurrenceRule(freq: .monthly, count: 1), start: start, calendar: cal),
            "Monatlich am 5. · 1 Termin"
        )
        XCTAssertEqual(
            Recurrence.describe(RecurrenceRule(freq: .yearly, interval: 3, count: 4), start: start, calendar: cal),
            "Alle 3 Jahre am 05.10. · 4 Termine"
        )
    }

    func testLabels() {
        XCTAssertEqual(
            RecurrenceFreq.allCases.map(Recurrence.label),
            ["Täglich", "Wöchentlich", "Monatlich", "Jährlich"]
        )
        XCTAssertEqual(Recurrence.weekdays.map(Recurrence.label), ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"])
        XCTAssertEqual(Recurrence.intervalLabel(.weekly), "Alle … Wochen")
    }
}
