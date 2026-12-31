import Foundation
@testable import Oscar

/// Fixed calendar so day math does not depend on the machine running the tests.
enum TestSupport {
    /// A client that never talks to anything; for models whose tests stay offline.
    static let client = APIClient(accountId: UUID(), baseURL: url("https://test.invalid"))

    static func url(_ string: String) -> URL {
        URL(string: string) ?? URL(fileURLWithPath: "/")
    }

    static func account(
        _ baseURL: String = "https://a.example",
        id: UUID = UUID(),
        instanceId: UUID = UUID(),
        name: String = "Oscar",
        userId: String = "u1",
        email: String = "a@example.org",
        userName: String = "Anna",
        needsReauth: Bool = false,
        webURL: String? = nil
    ) -> ServerAccount {
        ServerAccount(
            id: id,
            baseURL: url(baseURL),
            instanceId: instanceId,
            instanceName: name,
            userId: userId,
            email: email,
            userName: userName,
            needsReauth: needsReauth,
            webURL: webURL.map(url)
        )
    }

    static let calendar: Calendar = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/Luxembourg") ?? .current
        calendar.locale = Locale(identifier: "de_DE")
        return calendar
    }()

    /// Local date in the fixture calendar.
    static func date(_ year: Int, _ month: Int, _ day: Int, _ hour: Int = 0, _ minute: Int = 0) -> Date {
        let components = DateComponents(year: year, month: month, day: day, hour: hour, minute: minute)
        return calendar.date(from: components) ?? Date(timeIntervalSince1970: 0)
    }

    static func lux(_ year: Int, _ month: Int, _ day: Int, _ hour: Int = 0, _ minute: Int = 0) -> Date {
        date(year, month, day, hour, minute)
    }

    static func unit(_ id: String = "u1", name: String = "HLF 1") -> RosterUnitSummary {
        RosterUnitSummary(id: id, name: name, entityName: "CIS Nord", vehicleName: nil, rosterType: nil)
    }

    static func assignment(_ position: String, _ handle: String?, order: Int = 0) -> RosterAssignment {
        RosterAssignment(
            positionName: position,
            positionOrder: order,
            userHandle: handle,
            userDisplayName: handle ?? ""
        )
    }

    static func shift(
        _ id: String,
        start: Date,
        end: Date,
        status: String = "COMPLETE",
        assignments: [RosterAssignment] = []
    ) -> RosterShift {
        RosterShift(id: id, startAt: start, endAt: end, status: status, assignments: assignments)
    }

    static func event(
        _ id: String,
        calendarId: String = "c1",
        summary: String = "Termin",
        start: Date,
        end: Date,
        allDay: Bool = false,
        isRecurring: Bool = false,
        rrule: RecurrenceRule? = nil
    ) -> CalendarEvent {
        CalendarEvent(
            id: id,
            uid: id,
            calendarId: calendarId,
            summary: summary,
            startAt: start,
            endAt: end,
            allDay: allDay,
            isRecurring: isRecurring,
            rrule: rrule
        )
    }

    static func calendarItem(_ id: String, canWrite: Bool, kind: CalendarKind = .internal) -> CalendarListItem {
        CalendarListItem(
            id: id,
            name: "Kalender \(id)",
            description: nil,
            color: "#3b82f6",
            icon: "calendar",
            kind: kind,
            access: canWrite ? .write : .read,
            canWrite: canWrite,
            createdAt: Date(timeIntervalSince1970: 0),
            updatedAt: Date(timeIntervalSince1970: 0)
        )
    }
}

/// Shorthand for `TestSupport.date` — Luxembourg local time.
func lux(_ year: Int, _ month: Int, _ day: Int, _ hour: Int = 0, _ minute: Int = 0) -> Date {
    TestSupport.date(year, month, day, hour, minute)
}
