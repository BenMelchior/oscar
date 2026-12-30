import Foundation

/// A backup member's answer — wire values of `services/alarm_responses.rs`. A value this build
/// does not know decodes to `.unknown` instead of failing the whole payload; it is never sent.
enum AlarmResponseAnswer: Codable, Sendable, Hashable {
    case coming
    case comingLater
    case notComing
    case unknown

    /// The answers a member can pick, in button order.
    static let selectable: [AlarmResponseAnswer] = [.coming, .comingLater, .notComing]

    init(from decoder: Decoder) throws {
        let value = try decoder.singleValueContainer().decode(String.self)
        self = Self.selectable.first { $0.wireValue == value } ?? .unknown
    }

    func encode(to encoder: Encoder) throws {
        guard let wireValue else {
            throw EncodingError.invalidValue(
                self,
                EncodingError.Context(
                    codingPath: encoder.codingPath,
                    debugDescription: "An unknown answer cannot be sent"
                )
            )
        }
        var container = encoder.singleValueContainer()
        try container.encode(wireValue)
    }

    var wireValue: String? {
        switch self {
        case .coming: "coming"
        case .comingLater: "coming_later"
        case .notComing: "not_coming"
        case .unknown: nil
        }
    }

    var label: String {
        switch self {
        case .coming: "Ich komme"
        case .comingLater: "Komme später (>20 Min.)"
        case .notComing: "Ich komme nicht"
        case .unknown: "Unbekannt"
        }
    }

    /// The short titles of the overlay and dashboard buttons.
    var buttonTitle: String {
        switch self {
        case .coming: "Komme"
        case .comingLater: "Komme später"
        case .notComing: "Komme nicht"
        case .unknown: "Unbekannt"
        }
    }

    /// Coming or coming later — the answers that open the intervention without `alarms:view_details`.
    var grantsDetailAccess: Bool {
        self == .coming || self == .comingLater
    }
}

/// Why a person counts as coming: on the called shift (automatic) or a backup-group answer.
/// A role this build does not know decodes to `.unknown`.
enum RespondentRole: Decodable, Sendable, Equatable {
    case onDuty
    case backup
    case unknown

    init(from decoder: Decoder) throws {
        switch try decoder.singleValueContainer().decode(String.self) {
        case "on_duty": self = .onDuty
        case "backup": self = .backup
        default: self = .unknown
        }
    }

    var label: String {
        switch self {
        case .onDuty: "Schicht"
        case .backup: "Alarmgruppe"
        case .unknown: "Unbekannt"
        }
    }
}

/// The alarm fields every response payload carries.
struct AlarmResponseAlarm: Decodable, Sendable, Equatable {
    let alarmId: String
    let incidentNumber: String
    let keyword: String?
    let resourceCalled: String?
    let unitName: String?
    let shiftStatus: String?
    let alarmDatetime: Date?
    let respondUntil: Date
    let backupRequestedAt: Date?

    enum CodingKeys: String, CodingKey {
        case alarmId, incidentNumber, keyword, resourceCalled, unitName, shiftStatus
        case alarmDatetime, respondUntil, backupRequestedAt
    }
}

/// `GET`/`PUT /api/alarms/{id}/responses/me` — the caller's own view.
struct AlarmResponseContext: Decodable, Sendable, Equatable {
    let alarm: AlarmResponseAlarm
    let role: RespondentRole
    let isOpen: Bool
    let myAnswer: AlarmResponseAnswer?
    let respondedAt: Date?

    enum CodingKeys: String, CodingKey {
        case alarm, role, isOpen, myAnswer, respondedAt
    }
}

/// One name in the "Kommen" / "Kommen später" lists.
struct AlarmResponder: Decodable, Sendable, Equatable, Identifiable {
    let userId: String
    let displayName: String
    let handle: String
    let role: RespondentRole
    let respondedAt: Date?

    enum CodingKeys: String, CodingKey {
        case userId, displayName, handle, role, respondedAt
    }

    var id: String {
        userId
    }
}

struct AlarmResponseCounts: Decodable, Sendable, Equatable {
    let coming: Int
    let comingLater: Int
    let notComing: Int
    let noAnswer: Int
    let eligible: Int

    static let zero = AlarmResponseCounts(coming: 0, comingLater: 0, notComing: 0, noAnswer: 0, eligible: 0)

    enum CodingKeys: String, CodingKey {
        case coming, comingLater, notComing, noAnswer, eligible
    }
}

/// Answers ÷ eligible — `responseRate` in `frontend/src/lib/alarm-responses-api.ts`. The on-duty
/// crew counts as answered ("coming"), so the denominator is `eligible`, not the group size.
struct AlarmResponseRate: Sendable, Equatable {
    let answered: Int
    let eligible: Int
    let percent: Int

    init(_ counts: AlarmResponseCounts) {
        answered = counts.eligible - counts.noAnswer
        eligible = counts.eligible
        percent = counts.eligible == 0 ? 0 : Int((Double(answered * 100) / Double(counts.eligible)).rounded())
    }

    /// "{answered} / {eligible} Rückmeldungen · {pct} %"
    var text: String {
        "\(answered) / \(eligible) Rückmeldungen · \(percent) %"
    }
}

/// `GET /api/alarms/{id}/responses` — `coming` lists the on-duty crew first, then backup answers.
/// `hasRound` and `notComing` are newer than the endpoint: missing, they decode as `false` / `[]`.
struct AlarmResponsesSummary: Decodable, Sendable, Equatable {
    let alarmId: String
    let respondUntil: Date
    let isOpen: Bool
    let backupRequestedAt: Date?
    let backupGroupName: String?
    /// A round was started for this alarm (open or closed); without one there is no feedback block.
    let hasRound: Bool
    let coming: [AlarmResponder]
    let comingLater: [AlarmResponder]
    let notComing: [AlarmResponder]
    let counts: AlarmResponseCounts

    enum CodingKeys: String, CodingKey {
        case alarmId, respondUntil, isOpen, backupRequestedAt, backupGroupName, hasRound
        case coming, comingLater, notComing, counts
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        alarmId = try container.decode(String.self, forKey: .alarmId)
        respondUntil = try container.decode(Date.self, forKey: .respondUntil)
        isOpen = try container.decode(Bool.self, forKey: .isOpen)
        backupRequestedAt = try container.decodeIfPresent(Date.self, forKey: .backupRequestedAt)
        backupGroupName = try container.decodeIfPresent(String.self, forKey: .backupGroupName)
        hasRound = try container.decodeIfPresent(Bool.self, forKey: .hasRound) ?? false
        coming = try container.decode([AlarmResponder].self, forKey: .coming)
        comingLater = try container.decode([AlarmResponder].self, forKey: .comingLater)
        notComing = try container.decodeIfPresent([AlarmResponder].self, forKey: .notComing) ?? []
        counts = try container.decode(AlarmResponseCounts.self, forKey: .counts)
    }
}

/// One item of `GET /api/alarms/pending-responses`: the alarm fields flattened plus `role`, the
/// caller's own answer and the round's counts. The last three are newer than the endpoint and
/// default to "unanswered, no counts" when missing.
struct PendingAlarmResponse: Decodable, Sendable, Equatable, Identifiable {
    let alarmId: String
    let incidentNumber: String
    let keyword: String?
    let resourceCalled: String?
    let unitName: String?
    let shiftStatus: String?
    let alarmDatetime: Date?
    let respondUntil: Date
    let backupRequestedAt: Date?
    let role: RespondentRole
    let myAnswer: AlarmResponseAnswer?
    let respondedAt: Date?
    let counts: AlarmResponseCounts

    enum CodingKeys: String, CodingKey {
        case alarmId, incidentNumber, keyword, resourceCalled, unitName, shiftStatus
        case alarmDatetime, respondUntil, backupRequestedAt, role
        case myAnswer, respondedAt, counts
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        alarmId = try container.decode(String.self, forKey: .alarmId)
        incidentNumber = try container.decode(String.self, forKey: .incidentNumber)
        keyword = try container.decodeIfPresent(String.self, forKey: .keyword)
        resourceCalled = try container.decodeIfPresent(String.self, forKey: .resourceCalled)
        unitName = try container.decodeIfPresent(String.self, forKey: .unitName)
        shiftStatus = try container.decodeIfPresent(String.self, forKey: .shiftStatus)
        alarmDatetime = try container.decodeIfPresent(Date.self, forKey: .alarmDatetime)
        respondUntil = try container.decode(Date.self, forKey: .respondUntil)
        backupRequestedAt = try container.decodeIfPresent(Date.self, forKey: .backupRequestedAt)
        role = try container.decode(RespondentRole.self, forKey: .role)
        myAnswer = try container.decodeIfPresent(AlarmResponseAnswer.self, forKey: .myAnswer)
        respondedAt = try container.decodeIfPresent(Date.self, forKey: .respondedAt)
        counts = try container.decodeIfPresent(AlarmResponseCounts.self, forKey: .counts) ?? .zero
    }

    var id: String {
        alarmId
    }
}

struct PendingAlarmResponsesResponse: Decodable, Sendable, Equatable {
    let items: [PendingAlarmResponse]

    enum CodingKeys: String, CodingKey {
        case items
    }
}

/// `PUT /api/alarms/{id}/responses/me`
struct AlarmResponseSubmitRequest: Encodable, Sendable, Equatable {
    let answer: AlarmResponseAnswer

    enum CodingKeys: String, CodingKey {
        case answer
    }
}
