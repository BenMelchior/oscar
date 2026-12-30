@testable import Oscar
import XCTest

final class EventFormTests: XCTestCase {
    private let cal = TestSupport.calendar
    private let writable = [
        TestSupport.calendarItem("w", canWrite: true),
        TestSupport.calendarItem("r", canWrite: false)
    ]

    private func newForm(allDay: Bool = false) -> EventFormState {
        let defaults = allDay
            ? CalendarDates.allDaySlot(lux(2026, 10, 6), calendar: cal)
            : CalendarDates.defaultSlot(lux(2026, 10, 6), calendar: cal)
        return EventFormState(
            event: nil,
            writableCalendars: writable.filter(\.canWrite),
            defaults: defaults,
            calendar: cal
        )
    }

    func testNewFormPicksFirstWritableCalendarAndSlot() {
        let form = newForm()
        XCTAssertEqual(form.calendarId, "w")
        XCTAssertEqual(form.start, lux(2026, 10, 6, 9))
        XCTAssertEqual(form.end, lux(2026, 10, 6, 10))
        XCTAssertNil(form.repeatFreq)
        XCTAssertEqual(form.interval, "1")
        XCTAssertEqual(form.count, "10")
    }

    func testAllDayDefaultsShowInclusiveLastDay() {
        let form = newForm(allDay: true)
        XCTAssertTrue(form.allDay)
        XCTAssertEqual(form.start, lux(2026, 10, 6))
        XCTAssertEqual(form.end, lux(2026, 10, 6))
    }

    func testEditingAllDayEventConvertsExclusiveEnd() throws {
        let rule = RecurrenceRule(freq: .weekly, interval: 2, byWeekday: [.tu], count: 5)
        let event = TestSupport.event(
            "e",
            calendarId: "w",
            summary: "Übung",
            start: lux(2026, 10, 6, 12),
            end: lux(2026, 10, 8, 12),
            allDay: true,
            isRecurring: true,
            rrule: rule
        )
        let defaults = CalendarDates.defaultSlot(lux(2026, 10, 6), calendar: cal)
        let form = EventFormState(event: event, writableCalendars: writable, defaults: defaults, calendar: cal)
        XCTAssertEqual(form.start, lux(2026, 10, 6))
        XCTAssertEqual(form.end, lux(2026, 10, 7))
        XCTAssertEqual(form.repeatFreq, .weekly)
        XCTAssertEqual(form.interval, "2")
        XCTAssertEqual(form.weekdays, [.tu])
        XCTAssertEqual(form.endMode, .count)
        XCTAssertEqual(form.count, "5")
        XCTAssertFalse(form.ruleLocked)
        let payload = try form.buildPayload(calendar: cal)
        XCTAssertEqual(payload.startAt, lux(2026, 10, 6, 12))
        XCTAssertEqual(payload.endAt, lux(2026, 10, 8, 12), "inclusive 7 Oct → exclusive noon 8 Oct")
        XCTAssertEqual(payload.rrule, rule)
    }

    /// All-day events are Luxembourg dates; a phone in California must neither shift nor re-save them a day early.
    func testAllDayEventKeepsItsLuxembourgDateWestOfLuxembourg() throws {
        var pacific = Calendar(identifier: .gregorian)
        pacific.timeZone = try XCTUnwrap(TimeZone(identifier: "America/Los_Angeles"))
        let event = TestSupport.event(
            "e",
            calendarId: "w",
            summary: "Tag der offenen Tür",
            start: lux(2026, 10, 6),
            end: lux(2026, 10, 7),
            allDay: true
        )
        let october6 = try XCTUnwrap(pacific.date(from: DateComponents(year: 2026, month: 10, day: 6)))
        let defaults = CalendarDates.defaultSlot(october6, calendar: pacific)
        let form = EventFormState(event: event, writableCalendars: writable, defaults: defaults, calendar: pacific)
        XCTAssertEqual(form.start, october6)
        XCTAssertEqual(form.end, october6)

        let payload = try form.buildPayload(calendar: pacific)
        XCTAssertEqual(payload.startAt, lux(2026, 10, 6, 12))
        XCTAssertEqual(payload.endAt, lux(2026, 10, 7, 12))

        let days = (0 ..< 7).map { CalendarDates.addDays(october6, $0 - 2, calendar: pacific) }
        let cells = CalendarLayout.monthCells([event], days: days, calendar: pacific)
        XCTAssertEqual(cells.map(\.count), [0, 0, 1, 0, 0, 0, 0])
    }

    func testToggleAllDaySnapsTimes() {
        var form = newForm()
        form.setAllDay(true, calendar: cal)
        XCTAssertEqual(form.start, lux(2026, 10, 6))
        XCTAssertEqual(form.end, lux(2026, 10, 6))
        form.setAllDay(false, calendar: cal)
        XCTAssertEqual(form.start, lux(2026, 10, 6, 9))
        XCTAssertEqual(form.end, lux(2026, 10, 6, 10))
    }

    func testValidationErrorsUseDialogStrings() {
        var form = newForm()
        XCTAssertThrowsError(try form.buildPayload(calendar: cal)) { error in
            XCTAssertEqual(error as? EventFormError, .titleRequired)
            XCTAssertEqual((error as? EventFormError)?.errorDescription, "Titel erforderlich")
        }
        form.summary = "Test"
        form.end = form.start
        XCTAssertThrowsError(try form.buildPayload(calendar: cal)) { error in
            XCTAssertEqual((error as? EventFormError)?.errorDescription, "Ende muss nach dem Beginn liegen")
        }
        form.end = form.start.addingTimeInterval(3600)
        form.setRepeat(.daily, calendar: cal)
        form.interval = "100"
        XCTAssertThrowsError(try form.buildPayload(calendar: cal)) { error in
            XCTAssertEqual(
                (error as? EventFormError)?.errorDescription,
                "Wiederholungsintervall muss zwischen 1 und 99 liegen"
            )
        }
        form.interval = "1"
        form.endMode = .count
        form.count = "0"
        XCTAssertThrowsError(try form.buildPayload(calendar: cal)) { error in
            XCTAssertEqual((error as? EventFormError)?.errorDescription, "Anzahl muss zwischen 1 und 999 liegen")
        }
        form.endMode = .until
        form.until = lux(2026, 10, 1)
        XCTAssertThrowsError(try form.buildPayload(calendar: cal)) { error in
            XCTAssertEqual(
                (error as? EventFormError)?.errorDescription,
                "Enddatum der Wiederholung liegt vor dem Beginn"
            )
        }
        form.calendarId = ""
        XCTAssertThrowsError(try form.buildPayload(calendar: cal)) { error in
            XCTAssertEqual((error as? EventFormError)?.errorDescription, "Kalender wählen")
        }
    }

    func testWeeklyRuleDefaultsToStartWeekdayAndUntilIsEndOfDay() throws {
        var form = newForm()
        form.summary = "Serie"
        form.setRepeat(.weekly, calendar: cal)
        XCTAssertEqual(form.weekdays, [.tu])
        form.weekdays = []
        form.endMode = .until
        form.until = lux(2026, 12, 31)
        let rule = try XCTUnwrap(try form.buildRule(calendar: cal))
        XCTAssertEqual(rule.byWeekday, [.tu])
        XCTAssertEqual(rule.until, lux(2026, 12, 31, 23, 59).addingTimeInterval(59))
        XCTAssertEqual(form.recurrencePreview(calendar: cal), "Wöchentlich am Di · bis 31.12.2026")
    }

    func testLockedRuleSendsNullRecurrence() throws {
        let event = TestSupport.event(
            "e",
            calendarId: "w",
            summary: "Fremd",
            start: lux(2026, 10, 6, 9),
            end: lux(2026, 10, 6, 10),
            isRecurring: true,
            rrule: nil
        )
        let defaults = CalendarDates.defaultSlot(lux(2026, 10, 6), calendar: cal)
        var form = EventFormState(event: event, writableCalendars: writable, defaults: defaults, calendar: cal)
        XCTAssertTrue(form.ruleLocked)
        form.repeatFreq = .daily
        let payload = try form.buildPayload(calendar: cal)
        XCTAssertNil(payload.rrule)
        let json = try XCTUnwrap(String(data: APIClient.encoder.encode(payload), encoding: .utf8))
        XCTAssertTrue(json.contains("\"rrule\":null"), "rrule is written as null, never omitted: \(json)")
    }

    func testUpdateRequestFlattensEventAndAddsScope() throws {
        var form = newForm()
        form.summary = "Flat"
        let payload = try form.buildPayload(calendar: cal)
        let request = UpdateEventRequest(event: payload, scope: .following, occurrenceStart: lux(2026, 10, 6, 9))
        let data = try APIClient.encoder.encode(request)
        let object = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        XCTAssertEqual(object["summary"] as? String, "Flat")
        XCTAssertEqual(object["scope"] as? String, "following")
        XCTAssertEqual(object["occurrenceStart"] as? String, "2026-10-06T07:00:00Z")
        XCTAssertNil(object["event"])
    }
}
