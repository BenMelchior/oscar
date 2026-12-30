import SwiftUI

/// Calendar icon in a tinted rounded square — the `KioskCalendarIcon` wrapper used in
/// chips, the sidebar and the overview column.
struct CalendarIconBadge: View {
    let icon: String
    let color: String
    var size: CGFloat = 24
    var filled = true

    var body: some View {
        let tint = Color(hex: color)
        Image(systemName: CalendarAppearance.symbolName(for: icon))
            .font(.system(size: size * 0.5, weight: .semibold))
            .foregroundStyle(tint)
            .frame(width: size, height: size)
            .background(filled ? tint.opacity(0.15) : .clear, in: RoundedRectangle(cornerRadius: size * 0.25))
            .overlay(RoundedRectangle(cornerRadius: size * 0.25).strokeBorder(tint, lineWidth: filled ? 0 : 1))
    }
}
