import SwiftUI

/// Roster status pill — `components/ui/StatusBadge.tsx`, light and dark tones.
struct StatusBadge: View {
    let status: String

    @Environment(\.colorScheme) private var colorScheme

    private var normalized: String {
        status.trimmingCharacters(in: .whitespaces).uppercased()
    }

    var body: some View {
        let tone = Self.tone(for: normalized, dark: colorScheme == .dark)
        Text(normalized)
            .font(.system(size: 11, weight: .bold))
            .tracking(0.2)
            .foregroundStyle(tone.text)
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .background(tone.background, in: Capsule())
    }

    struct Tone {
        let background: Color
        let text: Color
    }

    private static let light: [String: Tone] = [
        "COMPLETE": Tone(background: Color(hex: "#16A34A"), text: .white),
        "PARTIAL": Tone(background: Color(hex: "#0891B2"), text: .white),
        "DEGRADED": Tone(background: Color(hex: "#2563EB"), text: .white),
        "INCOMPLETE": Tone(background: Color(hex: "#D97706"), text: .white),
        "EMPTY": Tone(background: Color(hex: "#DC2626"), text: .white)
    ]

    private static let dark: [String: Tone] = [
        "COMPLETE": Tone(background: Color(hex: "#166534"), text: Color(hex: "#DCFCE7")),
        "PARTIAL": Tone(background: Color(hex: "#155E75"), text: Color(hex: "#CFFAFE")),
        "DEGRADED": Tone(background: Color(hex: "#1E3A8A"), text: Color(hex: "#DBEAFE")),
        "INCOMPLETE": Tone(background: Color(hex: "#78350F"), text: Color(hex: "#FEF3C7")),
        "EMPTY": Tone(background: Color(hex: "#7F1D1D"), text: Color(hex: "#FEE2E2"))
    ]

    static func tone(for status: String, dark isDark: Bool) -> Tone {
        let tones = isDark ? dark : light
        return tones[status] ?? tones["EMPTY"] ?? Tone(background: .red, text: .white)
    }
}
