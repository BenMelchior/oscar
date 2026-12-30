import Foundation

// services/intervention_notifications.rs — camelCase.

/// `UnitInterventionNotificationSubscription`.
struct UnitSubscription: Decodable, Sendable, Identifiable, Equatable {
    let unitId: String
    let unitName: String
    let vehicleName: String?
    var pushEnabled: Bool
    var frontendEnabled: Bool

    var id: String {
        unitId
    }

    enum CodingKeys: String, CodingKey {
        case unitId, unitName, vehicleName, pushEnabled, frontendEnabled
    }

    var patch: PatchSubscription {
        PatchSubscription(
            unitId: unitId,
            pushEnabled: pushEnabled,
            frontendEnabled: frontendEnabled
        )
    }
}

/// `InterventionNotificationSettingsResponse`.
struct InterventionNotificationSettings: Decodable, Sendable, Equatable {
    let primaryEntityName: String?
    let units: [UnitSubscription]

    enum CodingKeys: String, CodingKey {
        case primaryEntityName, units
    }
}

/// `PatchInterventionNotificationSubscription`.
struct PatchSubscription: Encodable, Sendable, Equatable {
    let unitId: String
    let pushEnabled: Bool
    let frontendEnabled: Bool

    enum CodingKeys: String, CodingKey {
        case unitId, pushEnabled, frontendEnabled
    }
}

/// `PatchInterventionNotificationSettingsRequest` — `PUT` replaces the whole state.
struct UpdateSubscriptionsRequest: Encodable, Sendable, Equatable {
    let subscriptions: [PatchSubscription]

    enum CodingKeys: String, CodingKey {
        case subscriptions
    }
}
