import Foundation

/// Validation failures of the event editor, with the strings of
/// `frontend/src/components/calendar/EventDialog.tsx`.
enum EventFormError: Error, LocalizedError, Equatable {
    case intervalRange
    case untilInvalid
    case untilBeforeStart
    case countRange
    case titleRequired
    case dateInvalid
    case dateTimeInvalid
    case endBeforeStart
    case calendarRequired

    var errorDescription: String? {
        switch self {
        case .intervalRange: "Wiederholungsintervall muss zwischen 1 und 99 liegen"
        case .untilInvalid: "Enddatum der Wiederholung ungültig"
        case .untilBeforeStart: "Enddatum der Wiederholung liegt vor dem Beginn"
        case .countRange: "Anzahl muss zwischen 1 und 999 liegen"
        case .titleRequired: "Titel erforderlich"
        case .dateInvalid: "Datum ungültig"
        case .dateTimeInvalid: "Datum/Uhrzeit ungültig"
        case .endBeforeStart: "Ende muss nach dem Beginn liegen"
        case .calendarRequired: "Kalender wählen"
        }
    }
}

enum RecurrenceEndMode: String, Equatable, Sendable, CaseIterable, Identifiable {
    case never
    case until
    case count

    var id: String {
        rawValue
    }

    var label: String {
        switch self {
        case .never: "Nie"
        case .until: "Am"
        case .count: "Nach Anzahl"
        }
    }
}

/// The editor's form state — `EventFormState` + `initialFormState`, `toggleAllDay`,
/// `buildRule` and `buildPayload` of EventDialog.tsx. For all-day events `start` and
/// `end` are local midnights and `end` is the inclusive last day.
struct EventFormState: Equatable, Sendable {
    static let summaryLimit = 500
    static let locationLimit = 500
    static let descriptionLimit = 5000

    var calendarId: String
    var summary: String
    var location: String
    var description: String
    var allDay: Bool
    var start: Date
    var end: Date
    /// `nil` = "Nie".
    var repeatFreq: RecurrenceFreq?
    var interval: String
    var weekdays: [RecurrenceWeekday]
    var endMode: RecurrenceEndMode
    var until: Date
    var count: String
    /// `isRecurring && rrule == nil`: the rule cannot be shown; `rrule: null` is sent.
    let ruleLocked: Bool

    init(
        event: CalendarEvent?,
        writableCalendars: [CalendarListItem],
        defaults: EventDefaults,
        calendar: Calendar = .current
    ) {
        if let event {
            calendarId = event.calendarId
            summary = event.summary
            location = event.location ?? ""
            description = event.description ?? ""
            allDay = event.allDay
            let shownStart = CalendarDates.displayStart(event, calendar: calendar)
            start = event.allDay ? CalendarDates.startOfDay(shownStart, calendar: calendar) : event.startAt
            // All-day end is exclusive on the wire; show the inclusive last day.
            let shownEnd = CalendarDates.displayEnd(event, calendar: calendar)
            let lastDay = CalendarDates.addDays(shownEnd, -1, calendar: calendar)
            end = event.allDay ? CalendarDates.startOfDay(lastDay, calendar: calendar) : event.endAt
            ruleLocked = event.isRecurring && event.rrule == nil
        } else {
            calendarId = writableCalendars.first?.id ?? ""
            summary = ""
            location = ""
            description = ""
            allDay = defaults.allDay
            start = defaults.allDay ? CalendarDates.startOfDay(defaults.start, calendar: calendar) : defaults.start
            end = defaults.allDay
                ? CalendarDates.startOfDay(defaults.end.addingTimeInterval(-0.001), calendar: calendar)
                : defaults.end
            ruleLocked = false
        }
        let rule = event?.rrule
        repeatFreq = rule?.freq
        interval = String(max(rule?.interval ?? 1, 1))
        weekdays = rule?.byWeekday ?? []
        if let until = rule?.until {
            endMode = .until
            // An all-day series' `until` was written as 23:59:59 Luxembourg time.
            self.until = event?.allDay == true
                ? CalendarDates.sameDate(until, from: CalendarDates.allDayCalendar, in: calendar)
                : CalendarDates.startOfDay(until, calendar: calendar)
        } else {
            endMode = (rule?.count ?? 0) > 0 ? .count : .never
            until = CalendarDates.startOfDay(start, calendar: calendar)
        }
        count = (rule?.count ?? 0) > 0 ? String(rule?.count ?? 10) : "10"
    }

    /// The instant the recurrence rule is anchored on.
    var ruleStart: Date {
        start
    }

    /// `toggleAllDay`: all-day keeps the days; timed snaps to 09:00 and 10:00.
    mutating func setAllDay(_ value: Bool, calendar: Calendar = .current) {
        if value {
            start = CalendarDates.startOfDay(start, calendar: calendar)
            end = CalendarDates.startOfDay(end, calendar: calendar)
        } else {
            let newStart = calendar.date(bySettingHour: 9, minute: 0, second: 0, of: start) ?? start
            let newEnd = calendar.date(bySettingHour: 10, minute: 0, second: 0, of: end) ?? end
            start = newStart
            end = newEnd > newStart ? newEnd : newStart.addingTimeInterval(3600)
        }
        allDay = value
    }

    /// Changing the frequency resets the weekday chips to the start's weekday for weekly.
    mutating func setRepeat(_ freq: RecurrenceFreq?, calendar: Calendar = .current) {
        repeatFreq = freq
        weekdays = freq == .weekly ? [Recurrence.weekdayOf(ruleStart, calendar: calendar)] : []
    }

    mutating func toggleWeekday(_ weekday: RecurrenceWeekday) {
        if let index = weekdays.firstIndex(of: weekday) {
            weekdays.remove(at: index)
        } else {
            weekdays.append(weekday)
        }
    }

    func buildRule(calendar: Calendar = .current) throws -> RecurrenceRule? {
        guard let freq = repeatFreq else { return nil }
        guard let interval = Int(interval.trimmingCharacters(in: .whitespaces)), (1 ... 99).contains(interval) else {
            throw EventFormError.intervalRange
        }
        var rule = RecurrenceRule(freq: freq, interval: interval)
        if freq == .weekly {
            rule.byWeekday = weekdays.isEmpty ? [Recurrence.weekdayOf(ruleStart, calendar: calendar)] : weekdays
        }
        switch endMode {
        case .never:
            break
        case .until:
            let untilInstant = allDay
                ? CalendarDates.endOfDay(
                    of: CalendarDates.sameDate(until, from: calendar, in: CalendarDates.allDayCalendar),
                    calendar: CalendarDates.allDayCalendar
                )
                : CalendarDates.endOfDay(of: until, calendar: calendar)
            if untilInstant < ruleStart {
                throw EventFormError.untilBeforeStart
            }
            rule.until = untilInstant
        case .count:
            guard let count = Int(count.trimmingCharacters(in: .whitespaces)), (1 ... 999).contains(count) else {
                throw EventFormError.countRange
            }
            rule.count = count
        }
        return rule
    }

    /// `describeRecurrence` of the current rule, or `nil` while it is invalid or absent.
    func recurrencePreview(calendar: Calendar = .current) -> String? {
        guard repeatFreq != nil, let rule = try? buildRule(calendar: calendar) else { return nil }
        return Recurrence.describe(rule, start: ruleStart, calendar: calendar)
    }

    func buildPayload(calendar: Calendar = .current) throws -> UpsertEventRequest {
        guard !calendarId.isEmpty else { throw EventFormError.calendarRequired }
        let title = summary.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty else { throw EventFormError.titleRequired }
        let trimmedLocation = location.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedDescription = description.trimmingCharacters(in: .whitespacesAndNewlines)
        // A rule the form cannot represent is sent as null, never omitted.
        let rule = ruleLocked ? nil : try buildRule(calendar: calendar)

        let startAt: Date
        let endAt: Date
        if allDay {
            // The backend takes the Luxembourg date of these instants, so build them there:
            // noon is safely inside the chosen day. Exclusive end: the day after the last day.
            let lux = CalendarDates.allDayCalendar
            startAt = CalendarDates.noon(of: CalendarDates.sameDate(start, from: calendar, in: lux), calendar: lux)
            let lastNoon = CalendarDates.noon(of: CalendarDates.sameDate(end, from: calendar, in: lux), calendar: lux)
            endAt = CalendarDates.addDays(lastNoon, 1, calendar: lux)
        } else {
            startAt = start
            endAt = end
            if endAt <= startAt {
                throw EventFormError.endBeforeStart
            }
        }
        return UpsertEventRequest(
            summary: title,
            description: trimmedDescription.isEmpty ? nil : trimmedDescription,
            location: trimmedLocation.isEmpty ? nil : trimmedLocation,
            startAt: startAt,
            endAt: endAt,
            allDay: allDay,
            rrule: rule
        )
    }
}
