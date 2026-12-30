import Foundation

/// A timed event clipped to one day column of the week.
struct TimedSegment: Equatable, Sendable {
    let event: CalendarEvent
    /// 0 = Monday … 6 = Sunday.
    let dayIndex: Int
    let startMinute: Int
    let endMinute: Int
}

/// An all-day (or multi-day) event as a bar across day columns, inclusive indices.
struct AllDaySpan: Equatable, Sendable {
    let event: CalendarEvent
    let fromDay: Int
    let toDay: Int
    /// Row in the all-day area, assigned so bars never overlap.
    let lane: Int
}

struct WeekSplit: Equatable, Sendable {
    let timed: [TimedSegment]
    let allDay: [AllDaySpan]
}

/// Port of `frontend/src/lib/calendar-layout.ts`: which chips a month cell shows and how a
/// week's events split into timed segments and all-day spans.
enum CalendarLayout {
    static let minutesPerDay = 24 * 60

    /// Events shown in each cell: whole-day events first, then by start, then by title.
    static func monthCells(
        _ events: [CalendarEvent],
        days: [Date],
        calendar: Calendar = .current
    ) -> [[CalendarEvent]] {
        guard let gridStart = days.first else { return [] }
        var cells = Array(repeating: [CalendarEvent](), count: days.count)
        for event in events {
            let start = CalendarDates.displayStart(event, calendar: calendar)
            let end = CalendarDates.displayEnd(event, calendar: calendar)
            let lastInstant = max(start, end.addingTimeInterval(-0.001))
            let first = max(0, CalendarDates.dayIndex(of: start, from: gridStart, calendar: calendar))
            let last = min(days.count - 1, CalendarDates.dayIndex(of: lastInstant, from: gridStart, calendar: calendar))
            guard first <= last else { continue }
            for index in first ... last {
                cells[index].append(event)
            }
        }
        return cells.map { cell in
            cell.sorted { lhs, rhs in
                let wholeLhs = CalendarDates.spansWholeDay(lhs, calendar: calendar) ? 0 : 1
                let wholeRhs = CalendarDates.spansWholeDay(rhs, calendar: calendar) ? 0 : 1
                if wholeLhs != wholeRhs {
                    return wholeLhs < wholeRhs
                }
                if lhs.startAt != rhs.startAt {
                    return lhs.startAt < rhs.startAt
                }
                return lhs.summary.localizedCompare(rhs.summary) == .orderedAscending
            }
        }
    }

    /// Events of each day of a week (for the stacked phone layout), sorted like month cells.
    static func dayLists(_ events: [CalendarEvent], days: [Date], calendar: Calendar = .current) -> [[CalendarEvent]] {
        monthCells(events, days: days, calendar: calendar)
    }

    /// Split the week's events into timed segments (per day) and lane-assigned all-day spans.
    static func splitWeekEvents(
        _ events: [CalendarEvent],
        weekStart: Date,
        calendar: Calendar = .current
    ) -> WeekSplit {
        let weekEnd = CalendarDates.addDays(weekStart, 7, calendar: calendar)
        var timed: [TimedSegment] = []
        var spans: [UnlanedSpan] = []

        for event in events {
            let start = CalendarDates.displayStart(event, calendar: calendar)
            let end = CalendarDates.displayEnd(event, calendar: calendar)
            guard end > weekStart, start < weekEnd else { continue }
            if CalendarDates.spansWholeDay(event, calendar: calendar) {
                let lastInstant = end.addingTimeInterval(-0.001)
                spans.append(UnlanedSpan(
                    event: event,
                    fromDay: max(0, CalendarDates.dayIndex(of: start, from: weekStart, calendar: calendar)),
                    toDay: min(6, CalendarDates.dayIndex(of: lastInstant, from: weekStart, calendar: calendar))
                ))
                continue
            }
            let dayIndex = CalendarDates.dayIndex(of: event.startAt, from: weekStart, calendar: calendar)
            guard (0 ... 6).contains(dayIndex) else { continue }
            let startMinute = minutesOfDay(event.startAt, calendar: calendar)
            let endMinute = CalendarDates.isSameDay(event.startAt, event.endAt, calendar: calendar)
                ? max(startMinute + 15, minutesOfDay(event.endAt, calendar: calendar))
                : minutesPerDay
            timed.append(TimedSegment(
                event: event,
                dayIndex: dayIndex,
                startMinute: startMinute,
                endMinute: min(endMinute, minutesPerDay)
            ))
        }

        return WeekSplit(timed: timed, allDay: assignLanes(spans))
    }

    /// Longest-first greedy lanes: earlier start first, then longer span, then title.
    private static func assignLanes(_ unlaned: [UnlanedSpan]) -> [AllDaySpan] {
        let spans = unlaned.sorted { lhs, rhs in
            if lhs.fromDay != rhs.fromDay {
                return lhs.fromDay < rhs.fromDay
            }
            if lhs.toDay != rhs.toDay {
                return lhs.toDay > rhs.toDay
            }
            return lhs.event.summary.localizedCompare(rhs.event.summary) == .orderedAscending
        }
        var laneEnds: [Int] = []
        return spans.map { span -> AllDaySpan in
            let lane: Int
            if let free = laneEnds.firstIndex(where: { $0 < span.fromDay }) {
                lane = free
                laneEnds[free] = span.toDay
            } else {
                lane = laneEnds.count
                laneEnds.append(span.toDay)
            }
            return AllDaySpan(event: span.event, fromDay: span.fromDay, toDay: span.toDay, lane: lane)
        }
    }

    static func minutesOfDay(_ date: Date, calendar: Calendar = .current) -> Int {
        let parts = calendar.dateComponents([.hour, .minute], from: date)
        return (parts.hour ?? 0) * 60 + (parts.minute ?? 0)
    }
}

private struct UnlanedSpan {
    let event: CalendarEvent
    let fromDay: Int
    let toDay: Int
}
