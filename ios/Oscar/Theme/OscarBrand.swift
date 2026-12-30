import SwiftUI

// Brand palette. The semantic colours are asset-catalog colour sets with light and dark
// variants; the gradient stops are fixed because the app icon uses them in both modes.

extension Color {
    /// Oscar Blue — the global accent (#0B6CF0 light, #3B8AF9 dark).
    static let oscarBlue = Color("AccentColor")
    static let oscarBlueDeep = Color(red: 0x00 / 255, green: 0x47 / 255, blue: 0xDD / 255)
    static let oscarBlueMid = Color(red: 0x0B / 255, green: 0x6C / 255, blue: 0xF0 / 255)
    static let oscarSky = Color(red: 0x55 / 255, green: 0xCA / 255, blue: 0xFE / 255)

    static let brandBackground = Color("BrandBackground")
    static let brandSurface = Color("BrandSurface")
    static let brandSurfaceMuted = Color("BrandSurfaceMuted")
    static let brandBorder = Color("BrandBorder")
    static let brandPrimarySoft = Color("BrandPrimarySoft")
}

extension LinearGradient {
    /// The app-icon gradient: deep royal blue to sky, top-leading to bottom-trailing.
    static let oscarBrand = LinearGradient(
        colors: [.oscarBlueDeep, .oscarBlueMid, .oscarSky],
        startPoint: .topLeading,
        endPoint: .bottomTrailing
    )
}

/// The hydrant-with-radio-waves glyph of the app icon, drawn in a 1024 × 1024 design
/// space and scaled to fit the rect. Fill it with `FillStyle(eoFill: true)` — the port
/// ring and centre dot are cut out of the body by even-odd winding (`OscarGlyph` does it).
struct OscarMark: Shape {
    private static let designSize: CGFloat = 1024

    func path(in rect: CGRect) -> Path {
        let scale = min(rect.width, rect.height) / Self.designSize
        let offset = CGPoint(
            x: rect.midX - Self.designSize * scale / 2,
            y: rect.midY - Self.designSize * scale / 2
        )
        let transform = CGAffineTransform(translationX: offset.x, y: offset.y).scaledBy(x: scale, y: scale)
        return Self.designPath.applying(transform)
    }

    private static let designPath: Path = {
        var path = Path()
        path.addPath(capAndDome)
        path.addRoundedRect(CGRect(x: 329, y: 322, width: 366, height: 50), radius: 25)
        path.addRoundedRect(CGRect(x: 376, y: 392, width: 272, height: 402), radius: 8)
        // Port: even-odd turns the outer ring (95–116) and the centre dot into holes.
        let port = CGPoint(x: 512, y: 570)
        for radius in [116.0, 95.0, 49.5] {
            path.addEllipse(in: CGRect(x: port.x - radius, y: port.y - radius, width: radius * 2, height: radius * 2))
        }
        path.addRoundedRect(CGRect(x: 304, y: 814, width: 416, height: 52), radius: 16)
        for left in [307.0, 670.0] {
            path.addRoundedRect(CGRect(x: left, y: 443, width: 47, height: 191), radius: 12)
        }
        for left in [255.0, 732.0] {
            path.addRoundedRect(CGRect(x: left, y: 485, width: 37, height: 105), radius: 12)
        }
        path.addPath(waves)
        return path
    }()

    /// Cap and dome as one contour so they do not cancel each other under even-odd.
    private static let capAndDome: Path = {
        let domeCenter = CGPoint(x: 512, y: 304)
        let domeRadius: CGFloat = 138
        // Where the cap's vertical edges (x = 476 / 548) meet the dome circle.
        let meetAngle = Angle(degrees: -74.9)
        var path = Path()
        path.move(to: CGPoint(x: 490, y: 131))
        path.addLine(to: CGPoint(x: 534, y: 131))
        path.addArc(
            center: CGPoint(x: 534, y: 145), radius: 14, startAngle: .degrees(-90), endAngle: .zero, clockwise: false
        )
        path.addLine(to: CGPoint(x: 548, y: 170.8))
        path.addArc(center: domeCenter, radius: domeRadius, startAngle: meetAngle, endAngle: .zero, clockwise: false)
        path.addLine(to: CGPoint(x: 374, y: 304))
        path.addArc(
            center: domeCenter, radius: domeRadius,
            startAngle: .degrees(180), endAngle: .degrees(180) - meetAngle, clockwise: false
        )
        path.addLine(to: CGPoint(x: 476, y: 145))
        path.addArc(
            center: CGPoint(x: 490, y: 145), radius: 14,
            startAngle: .degrees(180), endAngle: .degrees(270), clockwise: false
        )
        path.closeSubpath()
        return path
    }()

    private static let waves: Path = {
        let left = CGPoint(x: 355, y: 514)
        let right = CGPoint(x: 669, y: 514)
        var strokes = Path()
        strokes.addArc(center: left, radius: 173, startAngle: .degrees(130), endAngle: .degrees(230), clockwise: false)
        strokes.move(to: CGPoint(x: left.x + 260 * cos(134 * .pi / 180), y: left.y + 260 * sin(134 * .pi / 180)))
        strokes.addArc(center: left, radius: 260, startAngle: .degrees(134), endAngle: .degrees(226), clockwise: false)
        strokes.move(to: CGPoint(x: right.x + 173 * cos(-50 * .pi / 180), y: right.y + 173 * sin(-50 * .pi / 180)))
        strokes.addArc(center: right, radius: 173, startAngle: .degrees(-50), endAngle: .degrees(50), clockwise: false)
        strokes.move(to: CGPoint(x: right.x + 260 * cos(-46 * .pi / 180), y: right.y + 260 * sin(-46 * .pi / 180)))
        strokes.addArc(center: right, radius: 260, startAngle: .degrees(-46), endAngle: .degrees(46), clockwise: false)
        return strokes.strokedPath(StrokeStyle(lineWidth: 44, lineCap: .round))
    }()
}

private extension Path {
    mutating func addRoundedRect(_ rect: CGRect, radius: CGFloat) {
        addRoundedRect(in: rect, cornerSize: CGSize(width: radius, height: radius))
    }
}

/// `OscarMark` filled with the correct winding rule.
struct OscarGlyph: View {
    var color: Color = .white

    var body: some View {
        OscarMark().fill(color, style: FillStyle(eoFill: true))
    }
}

/// The app icon in miniature: white glyph on the brand gradient, rounded like iOS icons.
struct OscarLogoTile: View {
    var size: CGFloat = 64

    var body: some View {
        OscarGlyph()
            .padding(size * 0.08)
            .frame(width: size, height: size)
            .background(LinearGradient.oscarBrand)
            .clipShape(RoundedRectangle(cornerRadius: size * 0.225, style: .continuous))
            .accessibilityHidden(true)
    }
}

/// Logo tile next to the product name.
struct OscarWordmark: View {
    var tileSize: CGFloat = 32

    var body: some View {
        HStack(spacing: tileSize * 0.3) {
            OscarLogoTile(size: tileSize)
            Text("Oscar")
                .font(.system(size: tileSize * 0.62, weight: .bold, design: .rounded))
                .foregroundStyle(.primary)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Oscar")
    }
}

/// Full-screen brand gradient with the glyph; shown while the session is restored, after
/// the static launch screen and before the first real screen.
struct SplashView: View {
    var body: some View {
        ZStack {
            LinearGradient.oscarBrand.ignoresSafeArea()
            VStack(spacing: 20) {
                OscarGlyph().frame(width: 120, height: 120)
                Text("Oscar")
                    .font(.system(size: 34, weight: .bold, design: .rounded))
                    .foregroundStyle(.white)
            }
            VStack {
                Spacer()
                ProgressView()
                    .tint(.white)
                    .padding(.bottom, 48)
            }
        }
    }
}

/// 50 pt gradient button with a white label; dims while disabled.
struct BrandButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.body.weight(.semibold))
            .foregroundStyle(.white)
            .frame(maxWidth: .infinity, minHeight: 50)
            .background(LinearGradient.oscarBrand)
            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            .opacity(isEnabled ? (configuration.isPressed ? 0.85 : 1) : 0.5)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
    }
}
