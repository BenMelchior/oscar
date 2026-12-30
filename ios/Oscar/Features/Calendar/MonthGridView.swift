import SwiftUI

/// 42 cells, out-of-month muted, today ringed, up to three chips and "+n weitere".
struct MonthGridView: View {
    static let maxChips = 3

    let anchor: Date
    let days: [Date]
    let cells: [[CalendarEvent]]
    let calendarById: [String: CalendarListItem]
    let canCreate: Bool
    let onEvent: (CalendarEvent) -> Void
    let onDay: (Date) -> Void
    let onMore: (Date) -> Void

    private let columns = Array(repeating: GridItem(.flexible(), spacing: 0), count: 7)

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                ForEach(RosterWeek.dayNames, id: \.self) { name in
                    Text(name)
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 6)
                }
            }
            Divider()
            LazyVGrid(columns: columns, spacing: 0) {
                ForEach(Array(days.enumerated()), id: \.element) { index, day in
                    MonthCell(
                        day: day,
                        events: index < cells.count ? cells[index] : [],
                        inMonth: Calendar.current.isDate(day, equalTo: anchor, toGranularity: .month),
                        isToday: Calendar.current.isDateInToday(day),
                        calendarById: calendarById,
                        canCreate: canCreate,
                        onEvent: onEvent,
                        onDay: onDay,
                        onMore: onMore
                    )
                }
            }
        }
        .background(Color.brandSurface)
    }
}

struct MonthCell: View {
    let day: Date
    let events: [CalendarEvent]
    let inMonth: Bool
    let isToday: Bool
    let calendarById: [String: CalendarListItem]
    let canCreate: Bool
    let onEvent: (CalendarEvent) -> Void
    let onDay: (Date) -> Void
    let onMore: (Date) -> Void

    private var shown: [CalendarEvent] {
        Array(events.prefix(MonthGridView.maxChips))
    }

    private var more: Int {
        events.count - shown.count
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("\(Calendar.current.component(.day, from: day))")
                .font(.caption2.weight(isToday ? .semibold : .regular))
                .foregroundStyle(isToday ? Color.white : (inMonth ? .primary : .secondary))
                .frame(width: 20, height: 20)
                .background(isToday ? Color.accentColor : .clear, in: Circle())
            ForEach(shown) { event in
                EventChip(event: event, calendar: calendarById[event.calendarId], compact: true) {
                    onEvent(event)
                }
            }
            if more > 0 {
                Button("+\(more) weitere") { onMore(day) }
                    .font(.system(size: 9))
                    .foregroundStyle(.secondary)
                    .buttonStyle(.plain)
            }
            Spacer(minLength: 0)
        }
        .padding(2)
        .frame(maxWidth: .infinity, minHeight: 88, alignment: .topLeading)
        .background(inMonth ? Color.clear : Color.brandSurfaceMuted.opacity(0.6))
        .overlay(alignment: .bottom) { Divider() }
        .overlay(alignment: .trailing) { Divider() }
        .contentShape(Rectangle())
        .onTapGesture {
            if canCreate {
                onDay(day)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(accessibilityText)
    }

    private var accessibilityText: String {
        let date = Formatters.dayMonthYear(day)
        return canCreate ? "Termin am \(date) anlegen" : date
    }
}
