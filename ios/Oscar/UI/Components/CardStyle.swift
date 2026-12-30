import SwiftUI

/// The grouped card: 14 pt continuous radius, hairline border, 16 pt padding. A brand-tinted
/// material lets the screen's watermark show through; Reduce Transparency gets the opaque surface.
struct CardStyle: ViewModifier {
    var padding: CGFloat = 16

    /// Brand tint over the material. Tune on device: dark mode should read lighter than the old
    /// opaque #111A2E block while text keeps 4.5:1.
    static let tintOpacity: Double = 0.55

    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: 14, style: .continuous)
        content
            .padding(padding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background { fill(shape) }
            .clipShape(shape)
            .overlay(shape.stroke(Color.brandBorder, lineWidth: 1))
    }

    @ViewBuilder
    private func fill(_ shape: RoundedRectangle) -> some View {
        if reduceTransparency {
            shape.fill(Color.brandSurface)
        } else {
            shape
                .fill(Color.brandSurface.opacity(Self.tintOpacity))
                .background(.regularMaterial, in: shape)
        }
    }
}

extension View {
    func card(padding: CGFloat = 16) -> some View {
        modifier(CardStyle(padding: padding))
    }
}

/// Screen background behind scrolling cards: the brand background with the logo watermark.
/// Lists and forms also need `.scrollContentBackground(.hidden)` to let it through.
struct ScreenBackground: ViewModifier {
    func body(content: Content) -> some View {
        content.background { OscarBackground() }
    }
}

extension View {
    func screenBackground() -> some View {
        modifier(ScreenBackground())
    }
}

extension Color {
    /// `#RRGGBB` → Color, falling back to the default calendar blue.
    init(hex: String?) {
        let rgb = CalendarAppearance.components(of: hex)
        self.init(red: rgb.red, green: rgb.green, blue: rgb.blue)
    }
}
