import Foundation

/// A server run as a public demo, and the guard text it answers for routes that reach real
/// people there.
extension APIClient {
    /// Demo servers only (404 elsewhere); one per 30 s per IP. A 403 keeps the guard's
    /// "In der Demo deaktiviert".
    func triggerDemoAlarm() async throws -> DemoAlarmResponse {
        do {
            return try await request("/api/demo/alarm", method: "POST")
        } catch let APIError.http(status, message) {
            throw APIError.http(status: status, message: Self.errorText(status, message, Self.demoMessage))
        }
    }

    /// `nil` keeps the server's message (the guard's 403 text).
    static func demoMessage(for status: Int) -> String? {
        switch status {
        case 404: "Dieser Server ist keine Demo-Instanz."
        case 429: "Bitte kurz warten"
        default: nil
        }
    }

    /// The 403 text a demo server answers for routes it switches off.
    static let demoGuardMessage = "In der Demo deaktiviert"

    /// A screen's fixed German text for `status`, else the server's message. The demo guard's
    /// 403 always wins: it says why the action is refused, "Keine Berechtigung" would mislead.
    static func errorText(_ status: Int, _ message: String?, _ local: (Int) -> String?) -> String? {
        if status == 403, message == demoGuardMessage {
            return message
        }
        return local(status) ?? message
    }
}
