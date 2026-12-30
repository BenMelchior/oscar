import SwiftUI

/// The dashboard look behind every screen: brand background with the hydrant glyph, large and
/// faint, centred on the trailing edge so only its leading half shows. It sits behind the
/// content, so it stays put while cards scroll over it.
struct OscarBackground: View {
    static let lightWatermarkOpacity = 0.11
    static let darkWatermarkOpacity = 0.14

    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        ZStack {
            Color.brandBackground
            GeometryReader { proxy in
                let side = min(proxy.size.width * 1.2, proxy.size.height * 0.85)
                OscarGlyph(color: .oscarBlue)
                    .frame(width: side, height: side)
                    .position(x: proxy.size.width, y: proxy.size.height / 2)
            }
            .opacity(colorScheme == .dark ? Self.darkWatermarkOpacity : Self.lightWatermarkOpacity)
            .clipped()
        }
        .ignoresSafeArea()
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
