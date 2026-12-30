import Foundation

/// Port of `frontend/src/lib/recurrence.ts`.
enum Recurrence {
    static let weekdays: [RecurrenceWeekday] = RecurrenceWeekday.allCases

    static func label(_ weekday: RecurrenceWeekday) -> String {
        switch weekday {
        case .mo: "Mo"
        case .tu: "Di"
        case .we: "Mi"
        case .th: "Do"
        case .fr: "Fr"
        case .sa: "Sa"
        case .su: "So"
        }
    }

    static func label(_ freq: RecurrenceFreq) -> String {
        switch freq {
        case .daily: "Täglich"
        case .weekly: "Wöchentlich"
        case .monthly: "Monatlich"
        case .yearly: "Jährlich"
        }
    }

    static func unitPlural(_ freq: RecurrenceFreq) -> String {
        switch freq {
        case .daily: "Tage"
        case .weekly: "Wochen"
        case .monthly: "Monate"
        case .yearly: "Jahre"
        }
    }

    /// `Alle … Tage` — the interval field label.
    static func intervalLabel(_ freq: RecurrenceFreq) -> String {
        "Alle … \(unitPlural(freq))"
    }

    /// Weekday id of a local date (Monday-first ids).
    static func weekdayOf(_ date: Date, calendar: Calendar = .current) -> RecurrenceWeekday {
        weekdays[RosterWeek.dayNameIndex(date, calendar: calendar)]
    }

    static func defaultRule(_ freq: RecurrenceFreq, start: Date, calendar: Calendar = .current) -> RecurrenceRule {
        RecurrenceRule(
            freq: freq,
            interval: 1,
            byWeekday: freq == .weekly ? [weekdayOf(start, calendar: calendar)] : []
        )
    }

    /// German one-liner such as "Alle 2 Wochen am Mo, Mi · bis 31.12.2026".
    static func describe(_ rule: RecurrenceRule, start: Date, calendar: Calendar = .current) -> String {
        var base = rule.interval <= 1
            ? label(rule.freq)
            : "Alle \(rule.interval) \(unitPlural(rule.freq))"
        switch rule.freq {
        case .weekly:
            let days = rule.byWeekday.isEmpty ? [weekdayOf(start, calendar: calendar)] : rule.byWeekday
            base += " am \(days.map(label).joined(separator: ", "))"
        case .monthly:
            base += " am \(calendar.component(.day, from: start))."
        case .yearly:
            base += " am \(Formatters.shortDate(start, calendar: calendar))"
        case .daily:
            break
        }
        if let until = rule.until {
            base += " · bis \(Formatters.dayMonthYear(until, calendar: calendar))"
        } else if let count = rule.count, count > 0 {
            base += " · \(count) \(count == 1 ? "Termin" : "Termine")"
        }
        return base
    }
}
