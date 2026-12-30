import SwiftUI

/// Prev / next / Heute, the range title and the Woche | Monat switch.
struct CalendarToolbar: View {
    let title: String
    let view: CalendarViewMode
    let onViewChange: (CalendarViewMode) -> Void
    let onPrev: () -> Void
    let onNext: () -> Void
    let onToday: () -> Void

    var body: some View {
        VStack(spacing: 8) {
            HStack(spacing: 8) {
                Button(action: onPrev) { Image(systemName: "chevron.left") }
                    .accessibilityLabel("Zurück")
                Button(action: onNext) { Image(systemName: "chevron.right") }
                    .accessibilityLabel("Weiter")
                Button("Heute", action: onToday)
                Spacer()
                Text(title)
                    .font(.subheadline.weight(.medium))
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            Picker("Ansicht", selection: Binding(get: { view }, set: onViewChange)) {
                ForEach(CalendarViewMode.allCases) { mode in
                    Text(mode.label).tag(mode)
                }
            }
            .pickerStyle(.segmented)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .background(Color.brandSurface)
    }
}
