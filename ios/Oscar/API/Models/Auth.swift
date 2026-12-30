import Foundation

// The backend is the contract; there is no OpenAPI spec and no generated client.
// Casing is MIXED on the wire: most responses use serde `rename_all = "camelCase"`,
// but `UserResponse.is_active` and the roster island in Rosters.swift arrive
// snake_case. Every model therefore spells its keys out explicitly — never set
// `.convertFromSnakeCase` on the shared decoder.

struct AuthResponse: Decodable, Sendable, Equatable {
    let token: String
    let refreshToken: String
    let user: User

    enum CodingKeys: String, CodingKey {
        case token, refreshToken, user
    }
}

struct ActiveMemberInternshipSummary: Decodable, Sendable, Equatable {
    let id: String
    let internshipId: String
    let internshipName: String

    enum CodingKeys: String, CodingKey {
        case id, internshipId, internshipName
    }
}

/// `overview_calendar_window_mode` — serde `rename_all = "snake_case"` on the enum,
/// so the values are plain lowercase words.
enum CalendarWindowMode: String, Codable, Sendable, Equatable {
    case days
    case events
}

/// Dashboard widget ids as the backend spells them (snake_case enum values).
enum OverviewDashboardWidgetId: String, Codable, Sendable, Equatable, CaseIterable {
    case currentShift = "current_shift"
    case calendar
    case interventionStats = "intervention_stats"
    case recentInterventions = "recent_interventions"
    case rosters
    case activitySurveys = "activity_surveys"
}

struct OverviewDashboardWidget: Codable, Sendable, Equatable, Identifiable {
    let id: OverviewDashboardWidgetId
    var visible: Bool

    enum CodingKeys: String, CodingKey {
        case id, visible
    }
}

/// Lenient on-the-wire form used while decoding `User`: unknown ids are dropped and
/// missing ids appended by `OverviewDashboard.normalize`, like the Expo parser.
struct RawDashboardWidget: Decodable, Sendable {
    let id: String?
    let visible: Bool?

    enum CodingKeys: String, CodingKey {
        case id, visible
    }
}

/// `UserResponse` in handlers/auth.rs. `is_active` is the one snake_case key.
struct User: Decodable, Sendable, Equatable {
    let id: String
    let name: String
    let email: String?
    let handle: String
    let isActive: Bool
    let roles: [String]
    let permissions: [String]
    let entityNames: [String]
    let hasAvatar: Bool
    let activeMemberInternship: ActiveMemberInternshipSummary?
    let overviewCalendarWindowMode: CalendarWindowMode
    let overviewCalendarWindowDays: Int
    let overviewCalendarWindowEvents: Int
    let overviewDashboardWidgets: [OverviewDashboardWidget]
    let recentInterventionsHours: Int
    let overviewRostersExpanded: Bool
    let mobileTabBar: [AppTab]

    enum CodingKeys: String, CodingKey {
        case id, name, email, handle, roles, permissions
        case isActive = "is_active"
        case entityNames
        case hasAvatar
        case activeMemberInternship
        case overviewCalendarWindowMode
        case overviewCalendarWindowDays
        case overviewCalendarWindowEvents
        case overviewDashboardWidgets
        case recentInterventionsHours
        case overviewRostersExpanded
        case mobileTabBar
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        name = try container.decodeIfPresent(String.self, forKey: .name) ?? ""
        email = try container.decodeIfPresent(String.self, forKey: .email)
        handle = try container.decodeIfPresent(String.self, forKey: .handle) ?? ""
        isActive = try container.decodeIfPresent(Bool.self, forKey: .isActive) ?? false
        roles = try container.decodeIfPresent([String].self, forKey: .roles) ?? []
        permissions = try container.decodeIfPresent([String].self, forKey: .permissions) ?? []
        entityNames = try container.decodeIfPresent([String].self, forKey: .entityNames) ?? []
        hasAvatar = try container.decodeIfPresent(Bool.self, forKey: .hasAvatar) ?? false
        activeMemberInternship = try container.decodeIfPresent(
            ActiveMemberInternshipSummary.self,
            forKey: .activeMemberInternship
        )
        overviewCalendarWindowMode = try container.decodeIfPresent(
            CalendarWindowMode.self,
            forKey: .overviewCalendarWindowMode
        ) ?? .days
        overviewCalendarWindowDays = try container.decodeIfPresent(
            Int.self,
            forKey: .overviewCalendarWindowDays
        ) ?? OverviewDashboard.defaultCalendarWindowDays
        overviewCalendarWindowEvents = try container.decodeIfPresent(
            Int.self,
            forKey: .overviewCalendarWindowEvents
        ) ?? OverviewDashboard.defaultCalendarWindowEvents
        let rawWidgets = try container.decodeIfPresent([RawDashboardWidget].self, forKey: .overviewDashboardWidgets)
        overviewDashboardWidgets = OverviewDashboard.normalize(rawWidgets)
        recentInterventionsHours = try container.decodeIfPresent(
            Int.self,
            forKey: .recentInterventionsHours
        ) ?? OverviewDashboard.defaultRecentInterventionsHours
        overviewRostersExpanded = try container.decodeIfPresent(
            Bool.self,
            forKey: .overviewRostersExpanded
        ) ?? false
        mobileTabBar = AppTab.bar(fromIds: try? container.decodeIfPresent([String].self, forKey: .mobileTabBar))
    }
}

/// `PatchUserPreferencesRequest` in services/user_preferences.rs — every field optional;
/// absent fields are left untouched by the server.
struct PatchUserPreferencesRequest: Encodable, Sendable, Equatable {
    var overviewCalendarWindowMode: CalendarWindowMode?
    var overviewCalendarWindowDays: Int?
    var overviewCalendarWindowEvents: Int?
    var overviewDashboardWidgets: [OverviewDashboardWidget]?
    var recentInterventionsHours: Int?
    var overviewRostersExpanded: Bool?
    var mobileTabBar: [AppTab]?

    enum CodingKeys: String, CodingKey {
        case overviewCalendarWindowMode
        case overviewCalendarWindowDays
        case overviewCalendarWindowEvents
        case overviewDashboardWidgets
        case recentInterventionsHours
        case overviewRostersExpanded
        case mobileTabBar
    }
}

/// `PATCH /api/auth/me` — the backend revokes every session after an email change.
struct UpdateEmailRequest: Encodable, Sendable, Equatable {
    let email: String

    enum CodingKeys: String, CodingKey {
        case email
    }
}

struct UpdateEmailResponse: Decodable, Sendable, Equatable {
    let user: User
    let sessionRevoked: Bool
    let message: String?

    enum CodingKeys: String, CodingKey {
        case user, sessionRevoked, message
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        user = try container.decode(User.self, forKey: .user)
        sessionRevoked = try container.decodeIfPresent(Bool.self, forKey: .sessionRevoked) ?? false
        message = try container.decodeIfPresent(String.self, forKey: .message)
    }
}
