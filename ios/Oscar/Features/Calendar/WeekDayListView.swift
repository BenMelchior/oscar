import SwiftUI

/// Stacked day list — the phone layout of the week view (`DayList.tsx`).
struct WeekDayListView: View {
    let days: [Date]
    let eventsByDay: [[CalendarEvent]]
    let calendarById: [String: CalendarListItem]
    let canCreate: Bool
    let onEvent: (CalendarEvent) -> Void
    let onDayHeader: (Date) -> Void

    private var total: Int {
        eventsByDay.reduce(0) { $0 + $1.count }
    }

    var body: some View {
        VStack(spacing: 0) {
            headers
            Divider()
            if total == 0 {
                VStack(spacing: 8) {
                    Image(systemName: "calendar")
                        .font(.system(size: 32))
                        .opacity(0.4)
                    Text("Keine Termine in dieser Woche.")
                        .font(.subheadline)
                }
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 48)
            } else {
                ForEach(Array(days.enumerated()), id: \.element) { index, day in
                    let events = index < eventsByDay.count ? eventsByDay[index] : []
                    if !events.isEmpty {
                        daySection(day, events: events)
                        Divider()
                    }
                }
            }
        }
        .background(Color.brandSurface)
    }

    /// Seven day headers; today highlighted. With write access a tap opens 09:00–10:00.
    private var headers: some View {
        HStack(spacing: 0) {
            ForEach(days, id: \.self) { day in
                let isToday = Calendar.current.isDateInToday(day)
                Button {
                    onDayHeader(day)
                } label: {
                    VStack(spacing: 2) {
                        Text(RosterWeek.dayNames[RosterWeek.dayNameIndex(day)])
                            .font(.caption2.weight(.medium))
                            .foregroundStyle(.secondary)
                        Text("\(Calendar.current.component(.day, from: day))")
                            .font(.callout.weight(isToday ? .bold : .regular))
                            .foregroundStyle(isToday ? Color.white : .primary)
                            .frame(width: 28, height: 28)
                            .background(isToday ? Color.accentColor : .clear, in: Circle())
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 8)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(!canCreate)
                .accessibilityLabel(Formatters.weekDayHeading(day))
            }
        }
    }

    private func daySection(_ day: Date, events: [CalendarEvent]) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(Formatters.weekDayHeading(day))
                .font(.caption.weight(.medium))
                .foregroundStyle(.secondary)
            ForEach(events) { event in
                VStack(alignment: .leading, spacing: 2) {
                    EventChip(event: event, calendar: calendarById[event.calendarId], showTime: false) {
                        onEvent(event)
                    }
                    Text(Self.detailLine(event, calendar: calendarById[event.calendarId]))
                        .font(.caption)
                        .monospacedDigit()
                        .foregroundStyle(.secondary)
                        .padding(.leading, 8)
                }
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// `HH:mm–HH:mm · Ort · Kalendername`.
    static func detailLine(_ event: CalendarEvent, calendar: CalendarListItem?) -> String {
        var parts = [CalendarDates.formatEventTime(event)]
        if let location = event.location, !location.isEmpty {
            parts.append(location)
        }
        if let calendar {
            parts.append(calendar.name)
        }
        return parts.joined(separator: " · ")
    }
}
