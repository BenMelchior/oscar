import Foundation

/// Attendance state of one member — wire values of `services/activities.rs`.
enum ParticipantState: String, Codable, Sendable, Equatable {
    case present
    case excused
    case absent

    var label: String {
        switch self {
        case .present: "Anwesend"
        case .excused: "Abgemeldet"
        case .absent: "Abwesend"
        }
    }
}

enum SurveyAnswer: String, Codable, Sendable, Equatable {
    case present
    case excused
}

enum SurveyState: String, Decodable, Sendable, Equatable {
    case notStarted = "not_started"
    case open
    case closed
}

/// `GET /api/activities/mine/surveys`
struct OpenSurveyItem: Decodable, Sendable, Equatable, Identifiable {
    let id: String
    let categoryName: String
    let groupName: String
    let description: String?
    let startAt: Date
    let endAt: Date
    let surveyClosesAt: Date?
    let myState: ParticipantState?

    enum CodingKeys: String, CodingKey {
        case id, categoryName, groupName, description, startAt, endAt, surveyClosesAt, myState
    }

    /// "{Kategorie} · {Datum}" — the label every client shows.
    var label: String {
        ActivityLabel.make(categoryName: categoryName, startAt: startAt)
    }
}

/// `GET /api/activities/{id}` as a member sees it (`participants` / `counts` are null there and
/// not modelled).
struct ActivityDetail: Decodable, Sendable, Equatable, Identifiable {
    let id: String
    let categoryName: String
    let groupName: String
    let description: String?
    let startAt: Date
    let endAt: Date
    let surveyState: SurveyState
    let surveyClosesAt: Date?
    let closedAt: Date?
    let isMember: Bool
    let myState: ParticipantState?

    enum CodingKeys: String, CodingKey {
        case id, categoryName, groupName, description, startAt, endAt
        case surveyState, surveyClosesAt, closedAt, isMember, myState
    }

    var label: String {
        ActivityLabel.make(categoryName: categoryName, startAt: startAt)
    }

    var isSurveyOpen: Bool {
        surveyState == .open && closedAt == nil
    }
}

/// `POST /api/activities/{id}/survey/respond`
struct ActivityParticipant: Decodable, Sendable, Equatable {
    let userId: String
    let displayName: String
    let handle: String
    let state: ParticipantState?
    let isMember: Bool
    let updatedAt: Date?

    enum CodingKeys: String, CodingKey {
        case userId, displayName, handle, state, isMember, updatedAt
    }
}

struct SurveyRespondRequest: Encodable, Sendable, Equatable {
    let answer: SurveyAnswer

    enum CodingKeys: String, CodingKey {
        case answer
    }
}

enum ActivityLabel {
    /// "Schulung · Mi, 12.11.2026 19:00" — mirrors `activity_label` on the backend.
    static func make(categoryName: String, startAt: Date, calendar: Calendar = .current) -> String {
        let name = categoryName.trimmingCharacters(in: .whitespaces)
        return "\(name) · \(Formatters.weekdayDateTime(startAt, calendar: calendar))"
    }
}
