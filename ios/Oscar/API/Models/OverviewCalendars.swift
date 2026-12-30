import Foundation

// `GET /api/auth/me/calendars` (services/kiosk_ical.rs) — camelCase. The feed and
// event shapes are shared with the kiosk boards.

struct OverviewCalendarEvent: Decodable, Sendable, Identifiable, Equatable {
    let id: String
    let uid: String?
    let summary: String
    let location: String?
    let description: String?
    let startAt: Date
    let endAt: Date
    let allDay: Bool

    enum CodingKeys: String, CodingKey {
        case id, uid, summary, location, description, startAt, endAt, allDay
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        uid = try container.decodeIfPresent(String.self, forKey: .uid)
        summary = try container.decodeIfPresent(String.self, forKey: .summary) ?? ""
        location = try container.decodeIfPresent(String.self, forKey: .location)
        description = try container.decodeIfPresent(String.self, forKey: .description)
        startAt = try container.decode(Date.self, forKey: .startAt)
        endAt = try container.decode(Date.self, forKey: .endAt)
        allDay = try container.decodeIfPresent(Bool.self, forKey: .allDay) ?? false
    }

    init(id: String, summary: String, location: String? = nil, startAt: Date, endAt: Date, allDay: Bool) {
        self.id = id
        uid = nil
        self.summary = summary
        self.location = location
        description = nil
        self.startAt = startAt
        self.endAt = endAt
        self.allDay = allDay
    }
}

struct OverviewCalendarFeed: Decodable, Sendable, Identifiable, Equatable {
    let feedId: String
    let name: String
    let color: String
    let icon: String
    let fetchedAt: Date?
    let events: [OverviewCalendarEvent]

    var id: String {
        feedId
    }

    enum CodingKeys: String, CodingKey {
        case feedId, name, color, icon, fetchedAt, events
    }
}

struct OverviewCalendarSettings: Decodable, Sendable, Equatable {
    let calendarWindowMode: CalendarWindowMode
    let calendarWindowDays: Int
    let calendarWindowEvents: Int

    enum CodingKeys: String, CodingKey {
        case calendarWindowMode, calendarWindowDays, calendarWindowEvents
    }
}

struct OverviewCalendarsPayload: Decodable, Sendable, Equatable {
    let calendars: [OverviewCalendarFeed]
    let settings: OverviewCalendarSettings

    enum CodingKeys: String, CodingKey {
        case calendars, settings
    }
}
