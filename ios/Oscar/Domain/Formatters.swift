import Foundation

/// de-DE date and name formatting shared by every screen. The Expo app formats with
/// `Intl.DateTimeFormat('de-DE', …)`; these `Date.FormatStyle` values are the Swift
/// equivalents and are `Sendable`, so they can live in statics.
enum Formatters {
    static let locale = Locale(identifier: "de_DE")

    private static func style(_ calendar: Calendar) -> Date.FormatStyle {
        Date.FormatStyle(locale: locale, calendar: calendar, timeZone: calendar.timeZone)
    }

    /// `HH:mm`
    static func time(_ date: Date, calendar: Calendar = .current) -> String {
        date.formatted(style(calendar).hour(.twoDigits(amPM: .omitted)).minute(.twoDigits))
    }

    /// `dd.MM.yy HH:mm` — `formatDateTime` in mobile/src/utils/dateTime.ts (comma removed).
    static func dateTime(_ date: Date, calendar: Calendar = .current) -> String {
        date.formatted(
            style(calendar)
                .day(.twoDigits).month(.twoDigits).year(.twoDigits)
                .hour(.twoDigits(amPM: .omitted)).minute(.twoDigits)
        ).replacingOccurrences(of: ",", with: "")
    }

    /// `Mi, 12.11.2026 19:00` — activity labels, same shape as the backend's `format_lux_datetime`.
    static func weekdayDateTime(_ date: Date, calendar: Calendar = .current) -> String {
        let weekday = date.formatted(style(calendar).weekday(.abbreviated))
            .replacingOccurrences(of: ".", with: "")
        let rest = date.formatted(
            style(calendar)
                .day(.twoDigits).month(.twoDigits).year(.defaultDigits)
                .hour(.twoDigits(amPM: .omitted)).minute(.twoDigits)
        ).replacingOccurrences(of: ",", with: "")
        return "\(weekday), \(rest)"
    }

    /// `Fr, 23.10.2026 19:00 – 21:00`, or both full timestamps when the activity spans days —
    /// `activityTimeRange` in the web's OpenSurveysWidget.
    static func activityTimeRange(_ start: Date, _ end: Date, calendar: Calendar = .current) -> String {
        let endText = calendar.isDate(start, inSameDayAs: end)
            ? time(end, calendar: calendar)
            : weekdayDateTime(end, calendar: calendar)
        return "\(weekdayDateTime(start, calendar: calendar)) – \(endText)"
    }

    /// `Montag, 06.10.26` — the day heading of the Shifts screen.
    static func shiftDayHeading(_ date: Date, calendar: Calendar = .current) -> String {
        date.formatted(style(calendar).weekday(.wide).day(.twoDigits).month(.twoDigits).year(.twoDigits))
    }

    /// `Montag, 06.10.2026`
    static func longDate(_ date: Date, calendar: Calendar = .current) -> String {
        date.formatted(style(calendar).weekday(.wide).day(.twoDigits).month(.twoDigits).year(.defaultDigits))
    }

    /// `06.10.2026`
    static func dayMonthYear(_ date: Date, calendar: Calendar = .current) -> String {
        date.formatted(style(calendar).day(.twoDigits).month(.twoDigits).year(.defaultDigits))
    }

    /// `06.10.`
    static func shortDate(_ date: Date, calendar: Calendar = .current) -> String {
        date.formatted(style(calendar).day(.twoDigits).month(.twoDigits))
    }

    /// `Mo., 6. Okt.` — the per-day section header of the week list.
    static func weekDayHeading(_ date: Date, calendar: Calendar = .current) -> String {
        date.formatted(style(calendar).weekday(.abbreviated).day().month(.abbreviated))
    }

    /// `Oktober 2026`
    static func monthYear(_ date: Date, calendar: Calendar = .current) -> String {
        date.formatted(style(calendar).month(.wide).year(.defaultDigits))
    }

    /// `Heute` or `Montag, 06.10.` — `formatDayLabel` in mobile/src/utils/calendar.ts.
    static func dayLabel(_ date: Date, now: Date = Date(), calendar: Calendar = .current) -> String {
        if calendar.isDate(date, inSameDayAs: now) {
            return "Heute"
        }
        return date.formatted(style(calendar).weekday(.wide).day(.twoDigits).month(.twoDigits))
    }

    /// `-` for a missing timestamp, matching the Expo list cells.
    static func timeOrDash(_ date: Date?, calendar: Calendar = .current) -> String {
        guard let date else { return "-" }
        return time(date, calendar: calendar)
    }

    /// Port of `mobile/src/utils/abbreviateName.ts`: "Max Mustermann" → "MUSTERMANN M.".
    static func abbreviateName(_ displayName: String) -> String {
        let parts = displayName
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .split(whereSeparator: { $0.isWhitespace })
            .map(String.init)
        guard let first = parts.first else { return "" }
        if parts.count == 1 {
            return first.uppercased()
        }
        let initial = String(first.prefix(1)).uppercased()
        let surname = parts.dropFirst().joined(separator: " ").uppercased()
        return "\(surname) \(initial)."
    }
}
