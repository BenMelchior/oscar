import Foundation

// handlers/calendars.rs, services/calendars.rs, services/ics.rs — camelCase; the
// enums are serde `rename_all = "lowercase"`.

enum CalendarKind: String, Codable, Sendable, Equatable {
    case `internal`
    case ical
}

enum CalendarAccess: String, Codable, Sendable, Equatable {
    case read
    case write
    case manage
}

struct CalendarListItem: Decodable, Sendable, Identifiable, Equatable {
    let id: String
    let name: String
    let description: String?
    let color: String
    let icon: String
    let kind: CalendarKind
    let access: CalendarAccess
    let canWrite: Bool
    let createdAt: Date
    let updatedAt: Date

    enum CodingKeys: String, CodingKey {
        case id, name, description, color, icon, kind, access, canWrite, createdAt, updatedAt
    }
}

enum RecurrenceFreq: String, Codable, Sendable, Equatable, CaseIterable, Identifiable {
    case daily
    case weekly
    case monthly
    case yearly

    var id: String {
        rawValue
    }
}

enum RecurrenceWeekday: String, Codable, Sendable, Equatable, CaseIterable, Identifiable {
    case mo, tu, we, th, fr, sa, su

    var id: String {
        rawValue
    }
}

/// `RecurrenceRule` in services/ics.rs. `until` and `count` are mutually exclusive.
struct RecurrenceRule: Codable, Sendable, Equatable {
    var freq: RecurrenceFreq
    var interval: Int
    var byWeekday: [RecurrenceWeekday]
    var until: Date?
    var count: Int?

    enum CodingKeys: String, CodingKey {
        case freq, interval, byWeekday, until, count
    }

    init(
        freq: RecurrenceFreq,
        interval: Int = 1,
        byWeekday: [RecurrenceWeekday] = [],
        until: Date? = nil,
        count: Int? = nil
    ) {
        self.freq = freq
        self.interval = interval
        self.byWeekday = byWeekday
        self.until = until
        self.count = count
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        freq = try container.decode(RecurrenceFreq.self, forKey: .freq)
        interval = try container.decodeIfPresent(Int.self, forKey: .interval) ?? 1
        byWeekday = try container.decodeIfPresent([RecurrenceWeekday].self, forKey: .byWeekday) ?? []
        until = try container.decodeIfPresent(Date.self, forKey: .until)
        count = try container.decodeIfPresent(Int.self, forKey: .count)
    }
}

/// `EditScope` — which occurrences of a series an edit or delete applies to.
enum EditScope: String, Codable, Sendable, Equatable {
    case this
    case following
    case all
}

/// `CalendarEvent`. `id` is unique per occurrence; `uid` addresses the stored object.
struct CalendarEvent: Decodable, Sendable, Identifiable, Equatable {
    let id: String
    let uid: String
    let calendarId: String
    let summary: String
    let description: String?
    let location: String?
    let startAt: Date
    let endAt: Date
    let allDay: Bool
    /// Original start of this occurrence (series only); passed back as `occurrenceStart`.
    let recurrenceId: Date?
    let isRecurring: Bool
    let isException: Bool
    let rrule: RecurrenceRule?
    let seriesStart: Date?

    enum CodingKeys: String, CodingKey {
        case id, uid, calendarId, summary, description, location, startAt, endAt, allDay
        case recurrenceId, isRecurring, isException, rrule, seriesStart
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        uid = try container.decode(String.self, forKey: .uid)
        calendarId = try container.decode(String.self, forKey: .calendarId)
        summary = try container.decodeIfPresent(String.self, forKey: .summary) ?? ""
        description = try container.decodeIfPresent(String.self, forKey: .description)
        location = try container.decodeIfPresent(String.self, forKey: .location)
        startAt = try container.decode(Date.self, forKey: .startAt)
        endAt = try container.decode(Date.self, forKey: .endAt)
        allDay = try container.decodeIfPresent(Bool.self, forKey: .allDay) ?? false
        recurrenceId = try container.decodeIfPresent(Date.self, forKey: .recurrenceId)
        isRecurring = try container.decodeIfPresent(Bool.self, forKey: .isRecurring) ?? false
        isException = try container.decodeIfPresent(Bool.self, forKey: .isException) ?? false
        rrule = try container.decodeIfPresent(RecurrenceRule.self, forKey: .rrule)
        seriesStart = try container.decodeIfPresent(Date.self, forKey: .seriesStart)
    }

    init(
        id: String,
        uid: String,
        calendarId: String,
        summary: String,
        description: String? = nil,
        location: String? = nil,
        startAt: Date,
        endAt: Date,
        allDay: Bool,
        recurrenceId: Date? = nil,
        isRecurring: Bool = false,
        isException: Bool = false,
        rrule: RecurrenceRule? = nil,
        seriesStart: Date? = nil
    ) {
        self.id = id
        self.uid = uid
        self.calendarId = calendarId
        self.summary = summary
        self.description = description
        self.location = location
        self.startAt = startAt
        self.endAt = endAt
        self.allDay = allDay
        self.recurrenceId = recurrenceId
        self.isRecurring = isRecurring
        self.isException = isException
        self.rrule = rrule
        self.seriesStart = seriesStart
    }
}

struct CalendarEventsResponse: Decodable, Sendable, Equatable {
    let from: Date
    let to: Date
    let calendars: [CalendarListItem]
    let events: [CalendarEvent]

    enum CodingKeys: String, CodingKey {
        case from, to, calendars, events
    }
}

/// `UpsertEventRequest`. `rrule` is always written — `null` removes the recurrence on
/// `scope=all`, so the editor must never "omit" it.
struct UpsertEventRequest: Encodable, Sendable, Equatable {
    var summary: String
    var description: String?
    var location: String?
    var startAt: Date
    var endAt: Date
    var allDay: Bool
    var rrule: RecurrenceRule?

    enum CodingKeys: String, CodingKey {
        case summary, description, location, startAt, endAt, allDay, rrule
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try encodeFields(into: &container)
    }

    func encodeFields(into container: inout KeyedEncodingContainer<CodingKeys>) throws {
        try container.encode(summary, forKey: .summary)
        try container.encode(description, forKey: .description)
        try container.encode(location, forKey: .location)
        try container.encode(startAt, forKey: .startAt)
        try container.encode(endAt, forKey: .endAt)
        try container.encode(allDay, forKey: .allDay)
        try container.encode(rrule, forKey: .rrule)
    }
}

/// `UpdateEventRequest` — the upsert fields flattened (`#[serde(flatten)]`) plus scope.
struct UpdateEventRequest: Encodable, Sendable, Equatable {
    let event: UpsertEventRequest
    let scope: EditScope
    let occurrenceStart: Date?

    enum CodingKeys: String, CodingKey {
        case scope, occurrenceStart
    }

    func encode(to encoder: Encoder) throws {
        var eventContainer = encoder.container(keyedBy: UpsertEventRequest.CodingKeys.self)
        try event.encodeFields(into: &eventContainer)
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(scope, forKey: .scope)
        try container.encode(occurrenceStart, forKey: .occurrenceStart)
    }
}
