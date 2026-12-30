import SwiftUI

/// Three count boxes of a response round — green coming, orange coming later, red not coming —
/// and, with `showRate`, the share of eligible people who answered. `ResponseCountBoxes.tsx`.
struct ResponseCountBoxes: View {
    let counts: AlarmResponseCounts
    var showRate = false

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                box(counts.coming, label: "Kommen", color: AlarmResponseAnswer.coming.color)
                box(counts.comingLater, label: "Kommen später", color: AlarmResponseAnswer.comingLater.color)
                box(counts.notComing, label: "Kommen nicht", color: AlarmResponseAnswer.notComing.color)
            }
            if showRate {
                let rate = AlarmResponseRate(counts)
                ProgressView(value: Double(rate.percent), total: 100)
                    .accessibilityLabel("Rückmeldequote")
                Text(rate.text)
                    .font(.subheadline)
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
            }
        }
    }

    private func box(_ value: Int, label: String, color: Color) -> some View {
        VStack(spacing: 2) {
            Text("\(value)")
                .font(.title.weight(.bold))
                .monospacedDigit()
            Text(label)
                .font(.caption.weight(.medium))
                .lineLimit(1)
                .minimumScaleFactor(0.8)
        }
        .foregroundStyle(color)
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity)
        .background(color.opacity(0.1), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .stroke(color.opacity(0.4), lineWidth: 1)
        )
        .accessibilityElement(children: .combine)
    }
}

extension AlarmResponseAnswer {
    var color: Color {
        switch self {
        case .coming: .green
        case .comingLater: .orange
        case .notComing: .red
        case .unknown: .gray
        }
    }

    var symbol: String {
        switch self {
        case .coming: "checkmark"
        case .comingLater: "clock"
        case .notComing: "xmark"
        case .unknown: "questionmark.circle"
        }
    }
}
