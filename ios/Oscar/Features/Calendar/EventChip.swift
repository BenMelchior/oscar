import SwiftUI

/// Compact chip: calendar tint at 15 %, left bar, icon, time for timed events, repeat
/// glyph for series — `EventChip` in EventItems.tsx.
struct EventChip: View {
    let event: CalendarEvent
    let calendar: CalendarListItem?
    var compact = false
    var showTime = true
    let onTap: () -> Void

    private var color: String {
        CalendarAppearance.normalizeColor(calendar?.color)
    }

    var body: some View {
        Button(action: onTap) {
            HStack(spacing: 4) {
                if let calendar {
                    Image(systemName: CalendarAppearance.symbolName(for: calendar.icon))
                        .font(.system(size: compact ? 8 : 11, weight: .semibold))
                        .foregroundStyle(Color(hex: color))
                }
                if showTime, !event.allDay, !compact {
                    Text(Formatters.time(event.startAt))
                        .monospacedDigit()
                        .foregroundStyle(.secondary)
                }
                Text(event.summary)
                    .fontWeight(.medium)
                    .lineLimit(1)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if event.isRecurring {
                    Image(systemName: "repeat")
                        .font(.system(size: compact ? 7 : 10))
                        .opacity(0.6)
                        .accessibilityLabel("Wiederholt sich")
                }
            }
            .font(compact ? .system(size: 9) : .footnote)
            .foregroundStyle(.primary)
            .padding(.vertical, compact ? 1 : 6)
            .padding(.horizontal, compact ? 3 : 8)
            .padding(.leading, 3)
            .background(Color(hex: color).opacity(0.15), in: RoundedRectangle(cornerRadius: compact ? 3 : 6))
            .overlay(alignment: .leading) {
                RoundedRectangle(cornerRadius: 1.5)
                    .fill(Color(hex: color))
                    .frame(width: 3)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(accessibilityText)
    }

    private var accessibilityText: String {
        guard let calendar else { return event.summary }
        return "\(event.summary) · \(calendar.name)"
    }
}
