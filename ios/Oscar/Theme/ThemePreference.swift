import Observation
import SwiftUI

/// Hell / Dunkel / System — `mobile/src/theme/preference.ts`.
enum AppTheme: String, CaseIterable, Identifiable, Sendable {
    case light
    case dark
    case system

    var id: String {
        rawValue
    }

    var label: String {
        switch self {
        case .light: "Hell"
        case .dark: "Dunkel"
        case .system: "System"
        }
    }

    var colorScheme: ColorScheme? {
        switch self {
        case .light: .light
        case .dark: .dark
        case .system: nil
        }
    }
}

/// The theme choice is not sensitive, so `UserDefaults` is the right store here (the
/// Expo app used SecureStore only because it had no other persistence). Colours are
/// the system semantic colours — the Expo palette is the HIG palette.
@MainActor
@Observable
final class ThemePreference {
    static let storageKey = "oscar_mobile_theme"

    var theme: AppTheme {
        didSet { UserDefaults.standard.set(theme.rawValue, forKey: Self.storageKey) }
    }

    init(defaults: UserDefaults = .standard) {
        let stored = defaults.string(forKey: Self.storageKey)
        theme = stored.flatMap(AppTheme.init(rawValue:)) ?? .system
    }

    var colorScheme: ColorScheme? {
        theme.colorScheme
    }
}
