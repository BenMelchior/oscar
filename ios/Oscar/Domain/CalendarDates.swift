import Foundation

enum CalendarViewMode: String, Equatable, Sendable, CaseIterable, Identifiable {
    case week
    case month

    var id: String {
        rawValue
    }

    var label: String {
        switch self {
        case .week: "Woche"
        case .month: "Monat"
        }
    }
}

/// `[start, end)` loaded for one view.
struct DateWindow: Equatable, Sendable {
    let start: Date
    let end: Date

    func contains(_ date: Date) -> Bool {
        date >= start && date < end
    }
}

/// Start, end and all-day flag of a new event — `EventDefaults` in EventDialog.tsx.
struct EventDefaults: Equatable, Sendable {
    let start: Date
    let end: Date
    let allDay: Bool
}

/// Port of `frontend/src/lib/calendar-dates.ts`. Everything is local time (the given
/// calendar); the backend stores UTC instants and resolves all-day events to
/// Luxembourg dates.
enum CalendarDates {
    static let secondsPerDay: TimeInterval = 86400

    static func startOfDay(_ date: Date, calendar: Calendar = .current) -> Date {
        calendar.startOfDay(for: date)
    }

    /// Monday of the week containing `date`.
    static func startOfWeek(_ date: Date, calendar: Calendar = .current) -> Date {
        RosterWeek.mondayOfWeek(date, calendar: calendar)
    }

    static func startOfMonth(_ date: Date, calendar: Calendar = .current) -> Date {
        let parts = calendar.dateComponents([.year, .month], from: date)
        return calendar.date(from: parts) ?? startOfDay(date, calendar: calendar)
    }

    static func addDays(_ date: Date, _ days: Int, calendar: Calendar = .current) -> Date {
        calendar.date(byAdding: .day, value: days, to: date) ?? date
    }

    /// First day of the month `months` away.
    static func addMonths(_ date: Date, _ months: Int, calendar: Calendar = .current) -> Date {
        let first = startOfMonth(date, calendar: calendar)
        return calendar.date(byAdding: .month, value: months, to: first) ?? first
    }

    static func isSameDay(_ lhs: Date, _ rhs: Date, calendar: Calendar = .current) -> Bool {
        calendar.isDate(lhs, inSameDayAs: rhs)
    }

    /// `YYYY-MM-DD` of a local date.
    static func dateKey(_ date: Date, calendar: Calendar = .current) -> String {
        let parts = calendar.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", parts.year ?? 0, parts.month ?? 0, parts.day ?? 0)
    }

    /// Local midnight of a `YYYY-MM-DD` key; `nil` when malformed.
    static func parseDateKey(_ key: String, calendar: Calendar = .current) -> Date? {
        let parts = key.split(separator: "-", omittingEmptySubsequences: false)
        guard parts.count == 3, parts[0].count == 4, parts[1].count == 2, parts[2].count == 2,
              let year = Int(parts[0]), let month = Int(parts[1]), let day = Int(parts[2]),
              (1 ... 12).contains(month), (1 ... 31).contains(day)
        else { return nil }
        let components = DateComponents(year: year, month: month, day: day)
        guard let date = calendar.date(from: components),
              calendar.component(.day, from: date) == day
        else { return nil }
        return date
    }

    /// The 7 days of the week starting at `monday`.
    static func weekDays(from monday: Date, calendar: Calendar = .current) -> [Date] {
        (0 ..< 7).map { addDays(monday, $0, calendar: calendar) }
    }

    /// 42 days (6 Monday-first rows) covering the month of `anchor`.
    static func monthGridDays(_ anchor: Date, calendar: Calendar = .current) -> [Date] {
        let first = startOfWeek(startOfMonth(anchor, calendar: calendar), calendar: calendar)
        return (0 ..< 42).map { addDays(first, $0, calendar: calendar) }
    }

    /// Noon local time of a day — safely inside the intended day in every zone.
    static func noon(of day: Date, calendar: Calendar = .current) -> Date {
        calendar.date(bySettingHour: 12, minute: 0, second: 0, of: startOfDay(day, calendar: calendar))
            ?? startOfDay(day, calendar: calendar).addingTimeInterval(12 * 3600)
    }

    /// 23:59:59 local of a day — the `until` instant of a recurrence.
    static func endOfDay(of day: Date, calendar: Calendar = .current) -> Date {
        calendar.date(bySettingHour: 23, minute: 59, second: 59, of: startOfDay(day, calendar: calendar))
            ?? addDays(startOfDay(day, calendar: calendar), 1, calendar: calendar).addingTimeInterval(-1)
    }

    /// Whole days between two local dates, DST-safe (what the JS rounds for).
    static func dayIndex(of date: Date, from start: Date, calendar: Calendar = .current) -> Int {
        calendar.dateComponents(
            [.day],
            from: startOfDay(start, calendar: calendar),
            to: startOfDay(date, calendar: calendar)
        ).day ?? 0
    }

    /// Month view loads the 42-day grid, week view the Monday-based week.
    static func window(for view: CalendarViewMode, anchor: Date, calendar: Calendar = .current) -> DateWindow {
        switch view {
        case .week:
            let monday = startOfWeek(anchor, calendar: calendar)
            return DateWindow(start: monday, end: addDays(monday, 7, calendar: calendar))
        case .month:
            let days = monthGridDays(anchor, calendar: calendar)
            let first = days.first ?? startOfDay(anchor, calendar: calendar)
            return DateWindow(start: first, end: addDays(first, days.count, calendar: calendar))
        }
    }

    /// A timed event that spans a day boundary or lasts a day or longer belongs with the all-day events.
    /// The backend stores all-day events as Europe/Luxembourg dates (`services/ics.rs`):
    /// `startAt` is Luxembourg midnight, `endAt` the exclusive next midnight. They are read
    /// there and shown on the same *calendar date* here; otherwise a phone west of
    /// Luxembourg shows (and on re-save, stores) the event one day early.
    static let allDayCalendar: Calendar = {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/Luxembourg") ?? .current
        return calendar
    }()

    /// Midnight in `target` of the calendar date `date` has in `source`.
    static func sameDate(_ date: Date, from source: Calendar, in target: Calendar) -> Date {
        let parts = source.dateComponents([.year, .month, .day], from: date)
        return target.date(from: parts) ?? date
    }

    /// Start of `event` as laid out on this device; all-day events keep their Luxembourg date.
    static func displayStart(_ event: CalendarEvent, calendar: Calendar = .current) -> Date {
        event.allDay ? sameDate(event.startAt, from: allDayCalendar, in: calendar) : event.startAt
    }

    /// Exclusive end of `event` as laid out on this device; all-day events keep their Luxembourg date.
    static func displayEnd(_ event: CalendarEvent, calendar: Calendar = .current) -> Date {
        event.allDay ? sameDate(event.endAt, from: allDayCalendar, in: calendar) : event.endAt
    }

    static func spansWholeDay(_ event: CalendarEvent, calendar: Calendar = .current) -> Bool {
        if event.allDay {
            return true
        }
        let lastInstant = event.endAt.addingTimeInterval(-0.001)
        return event.endAt.timeIntervalSince(event.startAt) >= secondsPerDay
            || !isSameDay(event.startAt, lastInstant, calendar: calendar)
    }

    /// `Ganztägig`, `Ganztägig · 3 Tage`, `09:00 – 10:00` or `09:00 – 07.10. 10:00`.
    static func formatEventTime(_ event: CalendarEvent, calendar: Calendar = .current) -> String {
        if event.allDay {
            let days = Int((event.endAt.timeIntervalSince(event.startAt) / secondsPerDay).rounded())
            return days > 1 ? "Ganztägig · \(days) Tage" : "Ganztägig"
        }
        let start = Formatters.time(event.startAt, calendar: calendar)
        let end = Formatters.time(event.endAt, calendar: calendar)
        if isSameDay(event.startAt, event.endAt, calendar: calendar) {
            return "\(start) – \(end)"
        }
        return "\(start) – \(Formatters.shortDate(event.endAt, calendar: calendar)) \(end)"
    }

    /// `Oktober 2026` for the month view, `06.10. – 12.10.2026` for the week.
    static func formatRangeTitle(
        _ window: DateWindow,
        view: CalendarViewMode,
        calendar: Calendar = .current
    ) -> String {
        switch view {
        case .month:
            return Formatters.monthYear(addDays(window.start, 7, calendar: calendar), calendar: calendar)
        case .week:
            let last = addDays(window.end, -1, calendar: calendar)
            let from = Formatters.shortDate(window.start, calendar: calendar)
            return "\(from) – \(Formatters.dayMonthYear(last, calendar: calendar))"
        }
    }

    /// 09:00–10:00 on `day` — the default slot for the toolbar button and day headers.
    static func defaultSlot(_ day: Date, calendar: Calendar = .current) -> EventDefaults {
        let midnight = startOfDay(day, calendar: calendar)
        let start = calendar.date(bySettingHour: 9, minute: 0, second: 0, of: midnight) ?? midnight
        let end = calendar.date(bySettingHour: 10, minute: 0, second: 0, of: midnight) ?? start.addingTimeInterval(3600)
        return EventDefaults(start: start, end: end, allDay: false)
    }

    /// The whole of `day` — what a tap on a month cell creates.
    static func allDaySlot(_ day: Date, calendar: Calendar = .current) -> EventDefaults {
        let start = startOfDay(day, calendar: calendar)
        return EventDefaults(start: start, end: addDays(start, 1, calendar: calendar), allDay: true)
    }
}
