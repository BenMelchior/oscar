import Foundation

struct RGBComponents: Equatable, Sendable {
    let red: Double
    let green: Double
    let blue: Double
}

/// Port of `frontend/src/lib/kiosk-calendar-appearance.ts`: the 17 icon ids the
/// backend allows, the default colour, and the SF Symbol for each icon.
enum CalendarAppearance {
    static let defaultColor = "#3b82f6"
    static let defaultIcon = "calendar"

    static let iconIds: [String] = [
        "calendar", "calendar-days", "briefcase", "users", "home", "car", "plane", "heart",
        "stethoscope", "graduation-cap", "wrench", "flame", "star", "trophy", "party-popper",
        "map-pin", "clock"
    ]

    private static let symbols: [String: String] = [
        "calendar": "calendar",
        "calendar-days": "calendar.day.timeline.left",
        "briefcase": "briefcase.fill",
        "users": "person.2.fill",
        "home": "house.fill",
        "car": "car.fill",
        "plane": "airplane",
        "heart": "heart.fill",
        "stethoscope": "stethoscope",
        "graduation-cap": "graduationcap.fill",
        "wrench": "wrench.fill",
        "flame": "flame.fill",
        "star": "star.fill",
        "trophy": "trophy.fill",
        "party-popper": "party.popper.fill",
        "map-pin": "mappin",
        "clock": "clock.fill"
    ]

    /// `#RRGGBB` or the default.
    static func normalizeColor(_ value: String?) -> String {
        let trimmed = (value ?? "").trimmingCharacters(in: .whitespaces)
        guard trimmed.count == 7, trimmed.hasPrefix("#"),
              trimmed.dropFirst().allSatisfy(\.isHexDigit)
        else { return defaultColor }
        return trimmed
    }

    static func normalizeIcon(_ value: String?) -> String {
        let id = (value ?? "").trimmingCharacters(in: .whitespaces).lowercased()
        return iconIds.contains(id) ? id : defaultIcon
    }

    static func symbolName(for icon: String?) -> String {
        symbols[normalizeIcon(icon)] ?? "calendar"
    }

    /// 0…1 components of a normalised colour.
    static func components(of color: String?) -> RGBComponents {
        let hex = normalizeColor(color).dropFirst()
        guard let value = UInt32(hex, radix: 16) else {
            return RGBComponents(red: 0.23, green: 0.51, blue: 0.96)
        }
        return RGBComponents(
            red: Double((value >> 16) & 0xFF) / 255,
            green: Double((value >> 8) & 0xFF) / 255,
            blue: Double(value & 0xFF) / 255
        )
    }
}
