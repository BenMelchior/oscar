import Foundation

/// The native pages. Raw values are the backend's `MobileTabId`; `allCases` is the default bar
/// and the menu order.
enum AppTab: String, Hashable, CaseIterable, Codable, Identifiable, Sendable {
    case overview
    case shifts
    case rosters
    case interventions
    case calendar

    var id: String {
        rawValue
    }

    /// Übersicht and Dienstpläne can be reordered but never leave the bar.
    var isRequired: Bool {
        self == .overview || self == .rosters
    }

    static let maxBarCount = 5

    /// Stored `mobileTabBar` → bar. Unknown ids (from a newer server) are dropped; a bar without
    /// both required tabs, or a missing one, reads as the default.
    static func bar(fromIds ids: [String]?) -> [AppTab] {
        guard let ids else { return allCases }
        var seen = Set<AppTab>()
        let tabs = ids.compactMap(AppTab.init(rawValue:)).filter { seen.insert($0).inserted }
        guard tabs.contains(.overview), tabs.contains(.rosters), tabs.count <= maxBarCount else {
            return allCases
        }
        return tabs
    }

    var title: String {
        switch self {
        case .overview: "Übersicht"
        case .shifts: "Schichten"
        case .rosters: "Dienstpläne"
        case .interventions: "Einsätze"
        case .calendar: "Kalender"
        }
    }

    var systemImage: String {
        switch self {
        case .overview: "square.grid.2x2"
        case .shifts: "clock"
        case .rosters: "calendar.badge.clock"
        case .interventions: "list.bullet"
        case .calendar: "calendar"
        }
    }
}

/// Pushed screens inside a tab's `NavigationStack`.
enum Route: Hashable, Sendable {
    /// A page that is not in the bar, opened from the menu or by a deep link.
    case page(AppTab)
    case interventionDetail(alarmId: String)
    /// `initialDay` carries the selected day over when switching roster from the title.
    case rosterDetail(unitId: String, focusOnCurrent: Bool, initialDay: Date? = nil)
    case activitySurvey(activityId: String)
}

/// What a deep link, a notification or an answered response round asks for. `alarmResponse`
/// opens the intervention's detail and refreshes the full-screen response overlay on top of it.
enum Destination: Hashable, Sendable {
    case overview
    case interventions
    case interventionDetail(alarmId: String)
    case rosterDetail(unitId: String)
    case activitySurvey(activityId: String)
    case alarmResponse(alarmId: String)
}

/// `oscar://` URLs: the magic link, the two screen links the Expo app registered, and the
/// web app's "add this instance" link.
enum DeepLink: Equatable, Sendable {
    case verify(token: String)
    case destination(Destination)
    /// `oscar://add-server?url=<web address>`, from the QR code in the web app. Only fills in
    /// and checks the login's address field; it never signs anyone in.
    case addServer(address: String)

    static func parse(_ url: URL) -> DeepLink? {
        guard url.scheme == "oscar", let components = URLComponents(url: url, resolvingAgainstBaseURL: false) else {
            return nil
        }
        // A token on any host is a magic link: the Expo app registered `oscar://auth/verify`
        // as well as `oscar://verify`, and mails with either form are in circulation.
        if let token = components.queryItems?.first(where: { $0.name == "token" })?.value, !token.isEmpty {
            return .verify(token: token)
        }
        if url.host == "add-server" {
            guard let address = components.queryItems?.first(where: { $0.name == "url" })?.value,
                  !address.isEmpty
            else { return nil }
            return .addServer(address: address)
        }
        let segments = components.path.split(separator: "/").map(String.init)
        return screen(host: url.host ?? "", id: segments.first).map(DeepLink.destination)
    }

    /// `oscar://{host}/{id}` → screen; only the interventions list works without an id.
    private static func screen(host: String, id: String?) -> Destination? {
        switch host {
        case "interventions":
            guard let id else { return .interventions }
            return .interventionDetail(alarmId: id)
        case "rosters":
            guard let id else { return nil }
            return .rosterDetail(unitId: id)
        case "activities":
            guard let id else { return nil }
            return .activitySurvey(activityId: id)
        case "alarm-response":
            guard let id else { return nil }
            return .alarmResponse(alarmId: id)
        default:
            return nil
        }
    }

    static func destination(for push: PushDestination) -> Destination? {
        switch push {
        case let .interventionDetail(alarmId): .interventionDetail(alarmId: alarmId)
        case .interventions: .interventions
        case let .activitySurvey(activityId): .activitySurvey(activityId: activityId)
        case let .alarmResponse(alarmId): .alarmResponse(alarmId: alarmId)
        case .open: nil
        }
    }
}
