import SwiftUI

/// Per-calendar visibility — the `CalendarSidebar` of the web page.
struct CalendarFilterSheet: View {
    let calendars: [CalendarListItem]
    let hidden: Set<String>
    let onToggle: (String) -> Void

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                if calendars.isEmpty {
                    Text("Dir sind noch keine Kalender freigegeben.")
                        .foregroundStyle(.secondary)
                } else {
                    ForEach(calendars) { item in
                        row(item)
                    }
                }
            }
            .listStyle(.insetGrouped)
            .scrollContentBackground(.hidden)
            .screenBackground()
            .navigationTitle("Kalender")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Fertig") { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }

    private func row(_ item: CalendarListItem) -> some View {
        let visible = !hidden.contains(item.id)
        return Button {
            onToggle(item.id)
        } label: {
            HStack(spacing: 10) {
                CalendarIconBadge(icon: item.icon, color: item.color, size: 22, filled: visible)
                Text(item.name)
                    .foregroundStyle(visible ? .primary : .secondary)
                    .lineLimit(1)
                Spacer()
                if let badge = Self.accessBadge(item) {
                    Text(badge)
                        .font(.system(size: 10, weight: .medium))
                        .textCase(.uppercase)
                        .foregroundStyle(.secondary)
                }
                Image(systemName: visible ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(visible ? Color.accentColor : .secondary)
            }
        }
        .accessibilityAddTraits(visible ? .isSelected : [])
    }

    static func accessBadge(_ item: CalendarListItem) -> String? {
        if item.kind == .ical {
            return "iCal"
        }
        if item.access == .read {
            return "Lesen"
        }
        return nil
    }
}
