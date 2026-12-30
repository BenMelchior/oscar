import Foundation

/// Anything with a start and an end instant — shifts and merged rows.
protocol TimeSpanning {
    var startAt: Date { get }
    var endAt: Date { get }
}

extension RosterShift: TimeSpanning {}

/// Port of `mobile/src/utils/rosterWeek.ts`. All day math is in the given calendar
/// (local time by default), like the JS `Date` setters.
enum RosterWeek {
    static let dayNames = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"]

    /// Local midnight of the Monday of the week containing `date`.
    static func mondayOfWeek(_ date: Date, calendar: Calendar = .current) -> Date {
        let day = calendar.startOfDay(for: date)
        let weekday = calendar.component(.weekday, from: day) // 1 = Sunday
        let offset = weekday == 1 ? -6 : 2 - weekday
        return calendar.date(byAdding: .day, value: offset, to: day) ?? day
    }

    static func weekDates(from monday: Date, calendar: Calendar = .current) -> [Date] {
        (0 ..< 7).compactMap { calendar.date(byAdding: .day, value: $0, to: monday) }
    }

    static func isSameDay(_ lhs: Date, _ rhs: Date, calendar: Calendar = .current) -> Bool {
        calendar.isDate(lhs, inSameDayAs: rhs)
    }

    /// Monday-first index 0…6 for the `dayNames` chips.
    static func dayNameIndex(_ date: Date, calendar: Calendar = .current) -> Int {
        let weekday = calendar.component(.weekday, from: date)
        return weekday == 1 ? 6 : weekday - 2
    }

    /// Inclusive on both ends, like the JS original.
    static func findCurrentShift<T: TimeSpanning>(_ shifts: [T], at now: Date = Date()) -> T? {
        shifts.first { now >= $0.startAt && now <= $0.endAt }
    }

    static func isActive(_ span: some TimeSpanning, at now: Date = Date()) -> Bool {
        now >= span.startAt && now <= span.endAt
    }

    static func shiftOverlapsDay(_ span: some TimeSpanning, day: Date, calendar: Calendar = .current) -> Bool {
        let dayStart = calendar.startOfDay(for: day)
        guard let nextDay = calendar.date(byAdding: .day, value: 1, to: dayStart) else { return false }
        let dayEnd = nextDay.addingTimeInterval(-0.001)
        return span.startAt <= dayEnd && span.endAt >= dayStart
    }

    static func shiftOverlapsWeek(_ span: some TimeSpanning, weekStart: Date, weekEnd: Date) -> Bool {
        span.startAt <= weekEnd && span.endAt >= weekStart
    }

    /// End of the week's Sunday (23:59:59.999), the way RosterDetailScreen computes it.
    static func weekEnd(from monday: Date, calendar: Calendar = .current) -> Date {
        guard let nextMonday = calendar.date(byAdding: .day, value: 7, to: monday) else { return monday }
        return nextMonday.addingTimeInterval(-0.001)
    }

    // MARK: Day pager

    /// The detail pager covers `anchor − span … anchor + span` days; mirrored by Android's `RosterWeek`.
    static let pagerSpanDays = 730

    static func pagerPageCount() -> Int {
        2 * pagerSpanDays + 1
    }

    /// Whole-day distance from `anchor` (DST-safe), shifted so `anchor` is page `pagerSpanDays`.
    static func page(for day: Date, anchor: Date, calendar: Calendar = .current) -> Int {
        let offset = calendar.dateComponents(
            [.day],
            from: calendar.startOfDay(for: anchor),
            to: calendar.startOfDay(for: day)
        ).day ?? 0
        return min(max(offset + pagerSpanDays, 0), pagerPageCount() - 1)
    }

    /// Local midnight of the page's day.
    static func day(forPage page: Int, anchor: Date, calendar: Calendar = .current) -> Date {
        CalendarDates.addDays(calendar.startOfDay(for: anchor), page - pagerSpanDays, calendar: calendar)
    }

    static func isInPager(_ day: Date, anchor: Date, calendar: Calendar = .current) -> Bool {
        let first = Self.day(forPage: 0, anchor: anchor, calendar: calendar)
        let last = Self.day(forPage: pagerPageCount() - 1, anchor: anchor, calendar: calendar)
        let start = calendar.startOfDay(for: day)
        return start >= first && start <= last
    }

    /// `day` itself when inside the pager, otherwise the nearest edge day.
    static func clampToPager(_ day: Date, anchor: Date, calendar: Calendar = .current) -> Date {
        if isInPager(day, anchor: anchor, calendar: calendar) {
            return day
        }
        return Self.day(forPage: page(for: day, anchor: anchor, calendar: calendar), anchor: anchor, calendar: calendar)
    }

    /// Pick the calendar day to show for an in-progress shift (prefers today when it overlaps).
    static func focusDay(for span: some TimeSpanning, at now: Date = Date(), calendar: Calendar = .current) -> Date {
        if isActive(span, at: now) {
            let today = calendar.startOfDay(for: now)
            if shiftOverlapsDay(span, day: today, calendar: calendar) {
                return today
            }
        }
        return span.startAt
    }
}
