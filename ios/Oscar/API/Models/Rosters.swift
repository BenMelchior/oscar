import Foundation

// MARK: - The snake_case island

//
// `services/roster.rs` carries no serde rename attribute, so every type in this
// file arrives snake_case while most of the API is camelCase.

/// `UnitListItem` — `GET /api/rosters`.
struct RosterUnit: Decodable, Sendable, Identifiable, Equatable {
    let id: String
    let name: String
    let entityName: String?
    let vehicleName: String?
    let rosterType: String?
    let currentShiftStatus: String?

    enum CodingKeys: String, CodingKey {
        case id, name
        case entityName = "entity_name"
        case vehicleName = "vehicle_name"
        case rosterType = "roster_type"
        case currentShiftStatus = "current_shift_status"
    }
}

/// `UnitRosterUnit` — the unit header inside shift and roster responses.
struct RosterUnitSummary: Decodable, Sendable, Identifiable, Equatable {
    let id: String
    let name: String
    let entityName: String?
    let vehicleName: String?
    let rosterType: String?

    enum CodingKeys: String, CodingKey {
        case id, name
        case entityName = "entity_name"
        case vehicleName = "vehicle_name"
        case rosterType = "roster_type"
    }
}

/// `RosterShiftResponse`.
struct RosterShift: Decodable, Sendable, Identifiable, Equatable {
    let id: String
    let startAt: Date
    let endAt: Date
    let status: String
    let assignments: [RosterAssignment]

    enum CodingKeys: String, CodingKey {
        case id, status, assignments
        case startAt = "start_at"
        case endAt = "end_at"
    }
}

/// `RosterAssignmentResponse`.
struct RosterAssignment: Decodable, Sendable, Equatable {
    let positionName: String
    let positionOrder: Int
    let userId: String?
    let userHandle: String?
    let userDisplayName: String
    let asProfessional: Bool?
    let isBarracked: Bool?

    enum CodingKeys: String, CodingKey {
        case positionName = "position_name"
        case positionOrder = "position_order"
        case userId = "user_id"
        case userHandle = "user_handle"
        case userDisplayName = "user_display_name"
        case asProfessional = "as_professional"
        case isBarracked = "is_barracked"
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        positionName = try container.decode(String.self, forKey: .positionName)
        positionOrder = try container.decodeIfPresent(Int.self, forKey: .positionOrder) ?? 0
        userId = try container.decodeIfPresent(String.self, forKey: .userId)
        userHandle = try container.decodeIfPresent(String.self, forKey: .userHandle)
        userDisplayName = try container.decodeIfPresent(String.self, forKey: .userDisplayName) ?? ""
        asProfessional = try container.decodeIfPresent(Bool.self, forKey: .asProfessional)
        isBarracked = try container.decodeIfPresent(Bool.self, forKey: .isBarracked)
    }

    init(
        positionName: String,
        positionOrder: Int,
        userId: String? = nil,
        userHandle: String?,
        userDisplayName: String,
        asProfessional: Bool? = nil,
        isBarracked: Bool? = nil
    ) {
        self.positionName = positionName
        self.positionOrder = positionOrder
        self.userId = userId
        self.userHandle = userHandle
        self.userDisplayName = userDisplayName
        self.asProfessional = asProfessional
        self.isBarracked = isBarracked
    }
}

/// One element of `GET /api/rosters/me/shifts` and the body of `GET /api/rosters/me/current`.
struct ShiftListItem: Decodable, Sendable, Identifiable, Equatable {
    let unit: RosterUnitSummary
    let shift: RosterShift

    var id: String {
        shift.id
    }

    enum CodingKeys: String, CodingKey {
        case unit, shift
    }
}

/// `UnitRosterResponse` — `GET /api/rosters/{unitId}`. `last_intervention` is ignored.
struct UnitRosterResponse: Decodable, Sendable, Equatable {
    let unit: RosterUnitSummary
    let shifts: [RosterShift]

    enum CodingKeys: String, CodingKey {
        case unit, shifts
    }
}
