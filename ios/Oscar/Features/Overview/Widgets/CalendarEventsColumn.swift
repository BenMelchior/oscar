import SwiftUI

/// One overview event with its feed's appearance — `CalendarEventView` in utils/calendar.ts.
struct OverviewEventRow: Identifiable, Equatable {
    let event: OverviewCalendarEvent
    let feedName: String
    let feedColor: String
    let feedIcon: String

    var id: String {
        "\(feedName)-\(event.id)"
    }
}

struct OverviewEventDay: Identifiable, Equatable {
    let day: Date
    let rows: [OverviewEventRow]

    var id: Date {
        day
    }
}

/// Events of all feeds grouped by local day — `components/CalendarEventsColumn.tsx`.
struct CalendarEventsColumn: View {
    let feeds: [OverviewCalendarFeed]

    private var days: [OverviewEventDay] {
        Self.group(feeds)
    }

    var body: some View {
        if days.isEmpty {
            Text("Keine Termine im gewählten Zeitraum")
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 16)
        } else {
            VStack(alignment: .leading, spacing: 12) {
                ForEach(days) { day in
                    VStack(alignment: .leading, spacing: 8) {
                        Text(Formatters.dayLabel(day.day))
                            .font(.footnote.weight(.medium))
                            .foregroundStyle(.secondary)
                        ForEach(day.rows) { row in
                            eventRow(row)
                        }
                    }
                }
            }
        }
    }

    private func eventRow(_ row: OverviewEventRow) -> some View {
        HStack(alignment: .top, spacing: 8) {
            CalendarIconBadge(icon: row.feedIcon, color: row.feedColor, size: 28)
            VStack(alignment: .leading, spacing: 2) {
                Text(row.event.summary)
                    .font(.callout.weight(.semibold))
                    .lineLimit(2)
                Text(Self.timeLabel(row.event))
                    .font(.caption)
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
                if let location = row.event.location, !location.isEmpty {
                    Text(location).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
                if feeds.count > 1 {
                    Text(row.feedName).font(.caption).foregroundStyle(.secondary).opacity(0.85)
                }
            }
        }
        .padding(8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.brandSurfaceMuted, in: RoundedRectangle(cornerRadius: 10))
        .overlay(alignment: .leading) {
            RoundedRectangle(cornerRadius: 2)
                .fill(Color(hex: row.feedColor))
                .frame(width: 4)
                .padding(.vertical, 4)
        }
    }

    /// `Ganztägig` or `HH:mm – HH:mm`.
    static func timeLabel(_ event: OverviewCalendarEvent) -> String {
        if event.allDay {
            return "Ganztägig"
        }
        return "\(Formatters.time(event.startAt)) – \(Formatters.time(event.endAt))"
    }

    /// `groupCalendarEvents`: flatten, sort by start, bucket by local day.
    static func group(_ feeds: [OverviewCalendarFeed], calendar: Calendar = .current) -> [OverviewEventDay] {
        let rows = feeds
            .flatMap { feed in
                feed.events.map { event in
                    OverviewEventRow(event: event, feedName: feed.name, feedColor: feed.color, feedIcon: feed.icon)
                }
            }
            .sorted { $0.event.startAt < $1.event.startAt }
        var order: [Date] = []
        var buckets: [Date: [OverviewEventRow]] = [:]
        for row in rows {
            // All-day feed events are Luxembourg dates, like the group calendars.
            let day = row.event.allDay
                ? CalendarDates.sameDate(row.event.startAt, from: CalendarDates.allDayCalendar, in: calendar)
                : calendar.startOfDay(for: row.event.startAt)
            if buckets[day] == nil {
                order.append(day)
            }
            buckets[day, default: []].append(row)
        }
        return order.sorted().map { OverviewEventDay(day: $0, rows: buckets[$0] ?? []) }
    }
}
