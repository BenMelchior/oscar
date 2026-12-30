import SwiftUI

/// "Einsatzstatistik" — three tappable counters; a tap opens the by-unit sheet.
struct InterventionStatsCard: View {
    let state: Loadable<InterventionStats>
    let onPeriod: (InterventionStatsPeriod) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            switch state {
            case .idle, .loading:
                InlineLoading()
            case let .failed(message):
                InlineError(message: message)
            case let .loaded(stats):
                HStack(spacing: 0) {
                    cell(value: stats.today, period: .today)
                    Divider()
                    cell(value: stats.thisWeek, period: .week)
                    Divider()
                    cell(value: stats.thisMonth, period: .month)
                }
                .padding(.vertical, 8)
            }
        }
        .dashboardSection("Einsatzstatistik")
    }

    private func cell(value: Int, period: InterventionStatsPeriod) -> some View {
        Button {
            onPeriod(period)
        } label: {
            VStack(spacing: 4) {
                Text("\(value)")
                    .font(.system(size: 32, weight: .bold))
                    .monospacedDigit()
                    .foregroundStyle(.primary)
                Text(period.label)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }
            .frame(maxWidth: .infinity)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(period.label): \(value)")
    }
}
