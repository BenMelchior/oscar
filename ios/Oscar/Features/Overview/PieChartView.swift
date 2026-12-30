import Charts
import SwiftUI

/// Pie of interventions per unit with a legend — `InterventionStatsPieChart.tsx`,
/// drawn with Swift Charts `SectorMark` instead of hand-built SVG paths.
struct PieChartView: View {
    let slices: [PieSlice]

    var body: some View {
        if slices.isEmpty {
            Text("Keine Einsätze in diesem Zeitraum")
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .padding(.vertical, 20)
        } else {
            VStack(spacing: 16) {
                Chart(slices) { slice in
                    SectorMark(angle: .value("Einsätze", slice.value), angularInset: 1)
                        .foregroundStyle(Color(hex: slice.colorHex))
                        .accessibilityLabel(slice.label)
                        .accessibilityValue("\(slice.value)")
                }
                .frame(width: 220, height: 220)
                legend
            }
            .padding(.vertical, 12)
        }
    }

    private var legend: some View {
        VStack(spacing: 8) {
            ForEach(slices) { slice in
                HStack(alignment: .top, spacing: 8) {
                    Circle()
                        .fill(Color(hex: slice.colorHex))
                        .frame(width: 12, height: 12)
                        .padding(.top, 3)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(slice.label).font(.body.weight(.semibold))
                        if let sublabel = slice.sublabel {
                            Text(sublabel).font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    Spacer()
                    let percent = InterventionStatsChart.formatPercentage(slice.percentage)
                    (Text("\(slice.value) ") + Text("(\(percent)%)").font(.caption))
                        .font(.subheadline)
                        .monospacedDigit()
                        .foregroundStyle(.secondary)
                }
            }
        }
        .frame(maxWidth: .infinity)
    }
}
