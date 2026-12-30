import Foundation

// handlers/alarms.rs and services/alarm.rs — camelCase throughout, except for the
// `calledShift` payload, which is the snake_case `RosterShift` from Rosters.swift.

/// A list or recent row that carries the server's per-alarm detail access.
protocol InterventionDetailAccess {
    /// `alarms:view_details`, or a "coming" / "coming later" answer in the current round.
    var canViewDetails: Bool { get }
}

/// `AlarmListItem` — only the fields the list renders. `canViewDetails` is newer than the
/// endpoint and defaults to `false` when missing.
struct InterventionListItem: Decodable, Sendable, Identifiable, Equatable, InterventionDetailAccess {
    let id: String
    let incidentNumber: String
    let alarmDatetime: Date?
    let keyword: String?
    let targetLocality: String?
    let resourceCalled: String?
    let canViewDetails: Bool

    enum CodingKeys: String, CodingKey {
        case id, incidentNumber, alarmDatetime, keyword, targetLocality, resourceCalled, canViewDetails
    }

    init(
        id: String,
        incidentNumber: String,
        alarmDatetime: Date?,
        keyword: String?,
        targetLocality: String?,
        resourceCalled: String?,
        canViewDetails: Bool = false
    ) {
        self.id = id
        self.incidentNumber = incidentNumber
        self.alarmDatetime = alarmDatetime
        self.keyword = keyword
        self.targetLocality = targetLocality
        self.resourceCalled = resourceCalled
        self.canViewDetails = canViewDetails
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        incidentNumber = try container.decode(String.self, forKey: .incidentNumber)
        alarmDatetime = try container.decodeIfPresent(Date.self, forKey: .alarmDatetime)
        keyword = try container.decodeIfPresent(String.self, forKey: .keyword)
        targetLocality = try container.decodeIfPresent(String.self, forKey: .targetLocality)
        resourceCalled = try container.decodeIfPresent(String.self, forKey: .resourceCalled)
        canViewDetails = try container.decodeIfPresent(Bool.self, forKey: .canViewDetails) ?? false
    }
}

/// `AlarmSearchResponse`: the wire key is `alarms` (the web client maps it to
/// `interventions` the same way).
struct InterventionSearchResponse: Decodable, Sendable, Equatable {
    let interventions: [InterventionListItem]
    let total: Int

    enum CodingKeys: String, CodingKey {
        case interventions = "alarms"
        case total
    }
}

/// `CalledShiftResponse`: one roster an alarm called, labelled with its unit. Outer keys are
/// camelCase; `shift` keeps the snake_case `RosterShift` shape.
struct CalledShift: Decodable, Sendable, Equatable {
    let unitId: String
    let unitName: String
    let shift: RosterShift

    enum CodingKeys: String, CodingKey {
        case unitId, unitName, shift
    }
}

/// `AlarmDetailResponse` — `AlarmDetail` flattened plus the called shifts.
struct InterventionDetail: Decodable, Sendable, Identifiable, Equatable {
    let id: String
    let incidentNumber: String
    let keyword: String?
    let description: String?
    let targetStreet: String?
    let targetLocality: String?
    let targetMunicipality: String?
    let targetRegion: String?
    let latitude: Double?
    let longitude: Double?
    let resourceCalled: String?
    let alarmDatetime: Date?
    /// Retention period over: patient, street, coordinates etc. are removed or about to be.
    /// Absent from a backend that predates the flag.
    let detailsExpired: Bool
    let calledShift: RosterShift?
    /// Every called unit with a shift at the alarm time, the linked shift first. A backend
    /// without `calledShifts` gives `calledShift` alone, with an empty unit name.
    let calledShifts: [CalledShift]

    enum CodingKeys: String, CodingKey {
        case id, incidentNumber, keyword, description
        case targetStreet, targetLocality, targetMunicipality, targetRegion
        case latitude, longitude, resourceCalled, alarmDatetime, detailsExpired, calledShift, calledShifts
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        incidentNumber = try container.decode(String.self, forKey: .incidentNumber)
        keyword = try container.decodeIfPresent(String.self, forKey: .keyword)
        description = try container.decodeIfPresent(String.self, forKey: .description)
        targetStreet = try container.decodeIfPresent(String.self, forKey: .targetStreet)
        targetLocality = try container.decodeIfPresent(String.self, forKey: .targetLocality)
        targetMunicipality = try container.decodeIfPresent(String.self, forKey: .targetMunicipality)
        targetRegion = try container.decodeIfPresent(String.self, forKey: .targetRegion)
        latitude = try container.decodeIfPresent(Double.self, forKey: .latitude)
        longitude = try container.decodeIfPresent(Double.self, forKey: .longitude)
        resourceCalled = try container.decodeIfPresent(String.self, forKey: .resourceCalled)
        alarmDatetime = try container.decodeIfPresent(Date.self, forKey: .alarmDatetime)
        detailsExpired = try container.decodeIfPresent(Bool.self, forKey: .detailsExpired) ?? false
        calledShift = try container.decodeIfPresent(RosterShift.self, forKey: .calledShift)
        if let shifts = try container.decodeIfPresent([CalledShift].self, forKey: .calledShifts) {
            calledShifts = shifts
        } else if let calledShift {
            calledShifts = [CalledShift(unitId: "", unitName: "", shift: calledShift)]
        } else {
            calledShifts = []
        }
    }
}

/// Coordinates come from `GET /api/alarms/{id}/location`. The app never geocodes:
/// intervention addresses are incident data and the backend is the only client
/// of the geocoding provider.
struct InterventionLocation: Decodable, Sendable, Equatable {
    let latitude: Double?
    let longitude: Double?

    enum CodingKeys: String, CodingKey {
        case latitude, longitude
    }
}

/// `canViewDetails` defaults to `false` when missing, as on `InterventionListItem`.
struct RecentInterventionItem: Decodable, Sendable, Identifiable, Equatable, InterventionDetailAccess {
    let id: String
    let incidentNumber: String
    let keyword: String?
    let resourceCalled: String?
    let alarmDatetime: Date?
    let canViewDetails: Bool

    enum CodingKeys: String, CodingKey {
        case id, incidentNumber, keyword, resourceCalled, alarmDatetime, canViewDetails
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        incidentNumber = try container.decode(String.self, forKey: .incidentNumber)
        keyword = try container.decodeIfPresent(String.self, forKey: .keyword)
        resourceCalled = try container.decodeIfPresent(String.self, forKey: .resourceCalled)
        alarmDatetime = try container.decodeIfPresent(Date.self, forKey: .alarmDatetime)
        canViewDetails = try container.decodeIfPresent(Bool.self, forKey: .canViewDetails) ?? false
    }
}

struct RecentInterventionsResponse: Decodable, Sendable, Equatable {
    let interventions: [RecentInterventionItem]

    enum CodingKeys: String, CodingKey {
        case interventions
    }
}

struct InterventionStats: Decodable, Sendable, Equatable {
    let today: Int
    let thisWeek: Int
    let thisMonth: Int

    enum CodingKeys: String, CodingKey {
        case today, thisWeek, thisMonth
    }
}

enum InterventionStatsPeriod: String, Codable, Sendable, Equatable, CaseIterable, Identifiable {
    case today
    case week
    case month

    var id: String {
        rawValue
    }

    /// `INTERVENTION_STATS_PERIOD_LABELS` in mobile/src/lib/intervention-stats.ts.
    var label: String {
        switch self {
        case .today: "Heute"
        case .week: "Diese Woche"
        case .month: "Dieser Monat"
        }
    }
}

struct InterventionStatsByUnitItem: Decodable, Sendable, Identifiable, Equatable {
    let unitId: String
    let unitName: String
    let entityName: String?
    let count: Int

    var id: String {
        unitId
    }

    enum CodingKeys: String, CodingKey {
        case unitId, unitName, entityName, count
    }
}

struct InterventionStatsByUnitResponse: Decodable, Sendable, Equatable {
    let period: InterventionStatsPeriod
    let total: Int
    let units: [InterventionStatsByUnitItem]

    enum CodingKeys: String, CodingKey {
        case period, total, units
    }
}
