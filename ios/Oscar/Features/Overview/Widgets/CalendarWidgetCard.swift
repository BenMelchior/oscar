import SwiftUI

/// "Kalender" widget wrapping the grouped event column.
struct CalendarWidgetCard: View {
    let state: Loadable<OverviewCalendarsPayload>

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            switch state {
            case .idle, .loading:
                LoadingView(text: "Wird geladen…")
            case let .failed(message):
                InlineError(message: message)
            case let .loaded(payload):
                if payload.calendars.allSatisfy(\.events.isEmpty) {
                    emptyState
                } else {
                    CalendarEventsColumn(feeds: payload.calendars)
                }
            }
        }
        .dashboardSection("Kalender")
    }

    private var emptyState: some View {
        VStack(spacing: 8) {
            Image(systemName: "calendar")
                .font(.system(size: 36))
                .foregroundStyle(.secondary)
            Text("Keine Termine im gewählten Zeitraum")
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 16)
    }
}
