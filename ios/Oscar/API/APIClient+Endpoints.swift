import Foundation

/// Every route the app consumes. Paths and shapes follow `backend/src/routes.rs` and
/// the handler structs in API/Models/.
extension APIClient {
    // MARK: - Instance

    /// Public, rate limited per IP. 404 on a backend older than the instance identity.
    func instanceInfo() async throws -> InstanceInfo {
        try await getPublic("/api/public/instance")
    }

    // MARK: - Me

    func me() async throws -> User {
        try await request("/api/auth/me")
    }

    func patchPreferences(_ body: PatchUserPreferencesRequest) async throws -> User {
        try await request("/api/auth/me/preferences", method: "PATCH", body: body)
    }

    func updateEmail(_ email: String) async throws -> UpdateEmailResponse {
        try await request("/api/auth/me", method: "PATCH", body: UpdateEmailRequest(email: email))
    }

    func avatar() async throws -> Data {
        try await requestData("/api/auth/me/avatar")
    }

    func uploadAvatar(_ jpeg: Data) async throws -> User {
        // The backend answers `{message}`, not the user; re-read `/me` for the new `hasAvatar`.
        _ = try await upload(
            path: "/api/auth/me/avatar",
            data: jpeg,
            mimeType: "image/jpeg",
            fileName: "avatar.jpg"
        )
        return try await me()
    }

    /// 404 means "there was none" and is not an error for the caller.
    func deleteAvatar() async throws {
        do {
            try await requestVoid("/api/auth/me/avatar", method: "DELETE")
        } catch APIError.http(404, _) {
            return
        }
    }

    // MARK: - Push

    func registerPushToken(_ body: RegisterPushTokenRequest) async throws {
        try await requestVoid("/api/auth/me/push-token", method: "POST", body: body)
    }

    /// Removes this device's token from the caller's account (sign-out on a shared phone).
    func unregisterPushToken(_ token: String) async throws {
        try await requestVoid(
            "/api/auth/me/push-token",
            method: "DELETE",
            body: UnregisterPushTokenRequest(token: token)
        )
    }

    /// Rate-limited server-side (one per 10 s, burst 3); the 429 body is plain text.
    func sendTestPush() async throws -> TestPushResult {
        do {
            return try await request("/api/auth/me/push-token/test", method: "POST")
        } catch APIError.http(429, _) {
            throw APIError.http(status: 429, message: Self.testPushRateLimited)
        }
    }

    static let testPushRateLimited = "Bitte kurz warten und erneut versuchen."

    // MARK: - Notification settings

    func interventionNotificationSettings() async throws -> InterventionNotificationSettings {
        try await request("/api/auth/me/intervention-notifications")
    }

    func updateInterventionNotificationSettings(
        _ subscriptions: [PatchSubscription]
    ) async throws -> InterventionNotificationSettings {
        try await request(
            "/api/auth/me/intervention-notifications",
            method: "PUT",
            body: UpdateSubscriptionsRequest(subscriptions: subscriptions)
        )
    }

    // MARK: - Calendar apps (CalDAV)

    /// 403 without `calendars:caldav`, 503 when the server runs with `CALDAV_ENABLED=false`.
    func calDavAccount() async throws -> CalDavAccount {
        try await mapCalDavErrors { try await request("/api/auth/me/caldav") }
    }

    /// 409 once ten devices are active, 422 for an empty or overlong name.
    func issueCalDavAppPassword(name: String) async throws -> IssuedCalDavAppPassword {
        try await mapCalDavErrors {
            try await request(
                "/api/auth/me/caldav/app-passwords",
                method: "POST",
                body: CalDavDeviceNameRequest(name: name)
            )
        }
    }

    func revokeCalDavAppPassword(id: String) async throws {
        try await mapCalDavErrors {
            try await requestVoid(
                "/api/auth/me/caldav/app-passwords/\(Self.pathComponent(id))",
                method: "DELETE"
            )
        }
    }

    /// The ticket URL serves the `.mobileconfig` once; open it in Safari, which hands it to Settings.
    func createCalDavProfileTicket(name: String) async throws -> CalDavProfileTicket {
        try await mapCalDavErrors {
            try await request(
                "/api/auth/me/caldav/profile-tickets",
                method: "POST",
                body: CalDavDeviceNameRequest(name: name)
            )
        }
    }

    // MARK: - Rosters

    func units() async throws -> [RosterUnit] {
        try await request("/api/rosters")
    }

    func myShifts(scope: String = "current") async throws -> [ShiftListItem] {
        try await request("/api/rosters/me/shifts", query: [URLQueryItem(name: "scope", value: scope)])
    }

    /// The body is `null` when the user is not on duty — decode through an optional.
    func myCurrentShift() async throws -> ShiftListItem? {
        try await request("/api/rosters/me/current") as ShiftListItem?
    }

    func unitRoster(id: String) async throws -> UnitRosterResponse {
        try await request("/api/rosters/\(Self.pathComponent(id))")
    }

    // MARK: - Interventions

    func searchInterventions(query: String? = nil, limit: Int, offset: Int) async throws -> InterventionSearchResponse {
        var items = [
            URLQueryItem(name: "limit", value: String(limit)),
            URLQueryItem(name: "offset", value: String(offset))
        ]
        if let query, !query.trimmingCharacters(in: .whitespaces).isEmpty {
            items.insert(URLQueryItem(name: "q", value: query.trimmingCharacters(in: .whitespaces)), at: 0)
        }
        return try await request("/api/alarms", query: items)
    }

    /// 403 and 404 carry the fixed German texts of the Expo client.
    func intervention(id: String) async throws -> InterventionDetail {
        do {
            return try await request("/api/alarms/\(Self.pathComponent(id))")
        } catch let APIError.http(status, message) {
            throw APIError.http(status: status, message: Self.errorText(status, message, Self.interventionMessage))
        }
    }

    /// Server-resolved coordinates. The app must never call a geocoding provider.
    func interventionLocation(id: String) async throws -> InterventionLocation {
        try await request("/api/alarms/\(Self.pathComponent(id))/location")
    }

    func recentInterventions() async throws -> [RecentInterventionItem] {
        let response: RecentInterventionsResponse = try await request("/api/alarms/recent")
        return response.interventions
    }

    func interventionStats() async throws -> InterventionStats {
        try await request("/api/alarms/stats")
    }

    func interventionStatsByUnit(period: InterventionStatsPeriod) async throws -> InterventionStatsByUnitResponse {
        try await request("/api/alarms/stats/by-unit", query: [URLQueryItem(name: "period", value: period.rawValue)])
    }

    /// Alarms whose backup group the caller is in and whose response window is still open, newest
    /// first. Only unanswered ones unless `includeAnswered` (the overlay and the dashboard box).
    func pendingAlarmResponses(includeAnswered: Bool = false) async throws -> [PendingAlarmResponse] {
        let query = includeAnswered ? [URLQueryItem(name: "includeAnswered", value: "true")] : []
        let response: PendingAlarmResponsesResponse = try await request("/api/alarms/pending-responses", query: query)
        return response.items
    }

    /// The caller's own answer; 403 when they are not in the alarm's backup group.
    func alarmResponseContext(alarmId: String) async throws -> AlarmResponseContext {
        try await mapAlarmResponseErrors {
            try await request("/api/alarms/\(Self.pathComponent(alarmId))/responses/me")
        }
    }

    /// 409 once the window has closed.
    func submitAlarmResponse(alarmId: String, answer: AlarmResponseAnswer) async throws -> AlarmResponseContext {
        try await mapAlarmResponseErrors {
            try await request(
                "/api/alarms/\(Self.pathComponent(alarmId))/responses/me",
                method: "PUT",
                body: AlarmResponseSubmitRequest(answer: answer)
            )
        }
    }

    /// Who is coming — gated like the detail itself: `alarms:view_details`, or answered coming /
    /// coming later in the current round.
    func alarmResponses(alarmId: String) async throws -> AlarmResponsesSummary {
        try await mapAlarmResponseErrors {
            try await request("/api/alarms/\(Self.pathComponent(alarmId))/responses")
        }
    }

    // MARK: - Overview calendars

    func overviewCalendars() async throws -> OverviewCalendarsPayload {
        try await request("/api/auth/me/calendars")
    }

    // MARK: - Calendars

    func calendars() async throws -> [CalendarListItem] {
        try await mapCalendarErrors { try await request("/api/calendars") }
    }

    func calendarEvents(from: Date, to: Date) async throws -> CalendarEventsResponse {
        try await mapCalendarErrors {
            try await request("/api/calendars/events", query: [
                URLQueryItem(name: "from", value: Timestamp.format(from)),
                URLQueryItem(name: "to", value: Timestamp.format(to))
            ])
        }
    }

    func createEvent(calendarId: String, _ body: UpsertEventRequest) async throws -> CalendarEvent {
        try await mapCalendarErrors {
            try await request("/api/calendars/\(Self.pathComponent(calendarId))/events", method: "POST", body: body)
        }
    }

    func updateEvent(
        calendarId: String,
        uid: String,
        _ body: UpsertEventRequest,
        scope: EditScope,
        occurrenceStart: Date?
    ) async throws -> CalendarEvent {
        try await mapCalendarErrors {
            try await request(
                "/api/calendars/\(Self.pathComponent(calendarId))/events/\(Self.pathComponent(uid))",
                method: "PUT",
                body: UpdateEventRequest(event: body, scope: scope, occurrenceStart: occurrenceStart)
            )
        }
    }

    func deleteEvent(calendarId: String, uid: String, scope: EditScope, occurrenceStart: Date?) async throws {
        var query = [URLQueryItem(name: "scope", value: scope.rawValue)]
        if let occurrenceStart {
            query.append(URLQueryItem(name: "occurrenceStart", value: Timestamp.format(occurrenceStart)))
        }
        try await mapCalendarErrors {
            try await requestVoid(
                "/api/calendars/\(Self.pathComponent(calendarId))/events/\(Self.pathComponent(uid))",
                method: "DELETE",
                query: query
            )
        }
    }

    // MARK: - Activities

    func openActivitySurveys() async throws -> [OpenSurveyItem] {
        try await request("/api/activities/mine/surveys")
    }

    func activity(id: String) async throws -> ActivityDetail {
        try await mapActivityErrors {
            try await request("/api/activities/\(Self.pathComponent(id))")
        }
    }

    func respondToActivitySurvey(id: String, answer: SurveyAnswer) async throws -> ActivityParticipant {
        try await mapActivityErrors {
            try await request(
                "/api/activities/\(Self.pathComponent(id))/survey/respond",
                method: "POST",
                body: SurveyRespondRequest(answer: answer)
            )
        }
    }

    // MARK: - Error texts

    static func activityMessage(for status: Int) -> String? {
        switch status {
        case 404: "Aktivität nicht gefunden"
        default: nil
        }
    }

    private func mapActivityErrors<T: Sendable>(_ operation: () async throws -> T) async throws -> T {
        do {
            return try await operation()
        } catch let APIError.http(status, message) {
            throw APIError.http(status: status, message: Self.errorText(status, message, Self.activityMessage))
        }
    }

    /// The strings of `frontend/src/lib/calendars-api.ts`; `nil` keeps the server's message.
    static func calendarMessage(for status: Int) -> String? {
        switch status {
        case 403: "Keine Berechtigung"
        case 409: "Der Termin wurde zwischenzeitlich geändert. Bitte neu laden."
        case 502: "Kalenderserver nicht erreichbar"
        case 503: "Kalenderserver ist nicht konfiguriert"
        default: nil
        }
    }

    /// The server's texts are English; `nil` keeps them.
    static func calDavMessage(for status: Int) -> String? {
        switch status {
        case 403: "Keine Berechtigung"
        case 404: "Gerät nicht gefunden"
        case 409: "Es sind bereits 10 Geräte verbunden. Entferne zuerst eines."
        case 422: "Der Gerätename muss 1–100 Zeichen lang sein."
        case 429: "Bitte kurz warten und erneut versuchen."
        case 503: "Kalender-Apps sind auf diesem Server nicht verfügbar."
        default: nil
        }
    }

    private func mapCalDavErrors<T: Sendable>(_ operation: () async throws -> T) async throws -> T {
        do {
            return try await operation()
        } catch let APIError.http(status, message) {
            throw APIError.http(status: status, message: Self.errorText(status, message, Self.calDavMessage))
        }
    }

    static func interventionMessage(for status: Int) -> String? {
        switch status {
        case 403: "Kein Zugriff auf diesen Einsatz"
        case 404: "Einsatz nicht gefunden"
        default: nil
        }
    }

    /// The strings of `frontend/src/lib/alarm-responses-api.ts`; `nil` keeps the server's message.
    static func alarmResponseMessage(for status: Int) -> String? {
        switch status {
        case 403: "Du bist für diesen Einsatz nicht rückmeldeberechtigt"
        case 404: "Einsatz nicht gefunden"
        case 409: "Die Rückmeldefrist ist abgelaufen"
        default: nil
        }
    }

    private func mapAlarmResponseErrors<T: Sendable>(_ operation: () async throws -> T) async throws -> T {
        do {
            return try await operation()
        } catch let APIError.http(status, message) {
            throw APIError.http(status: status, message: Self.errorText(status, message, Self.alarmResponseMessage))
        }
    }

    private func mapCalendarErrors<T: Sendable>(_ operation: () async throws -> T) async throws -> T {
        do {
            return try await operation()
        } catch let APIError.http(status, message) {
            throw APIError.http(status: status, message: Self.errorText(status, message, Self.calendarMessage))
        }
    }

    /// One percent-encoded path segment. `/` is escaped too (CalDAV UIDs from other
    /// clients may contain it), and `.`/`..` — which would walk up the API path when IDs
    /// arrive via deep links or push payloads — become `%2E`.
    static func pathComponent(_ raw: String) -> String {
        if raw == "." || raw == ".." {
            return String(repeating: "%2E", count: raw.count)
        }
        var allowed = CharacterSet.urlPathAllowed
        allowed.remove("/")
        return raw.addingPercentEncoding(withAllowedCharacters: allowed) ?? ""
    }
}
