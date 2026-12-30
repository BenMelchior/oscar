import Foundation

/// One signed-in Oscar server. Identity is the server URL: there is one account per URL, and
/// re-adding a URL re-logs that entry (same `id`, possibly another user). `id` is also the
/// Keychain slot of the refresh token (`TokenStore(account:)`) and the `APIClient` key in
/// `ClientRegistry`. `instanceId` attributes pushes (`instanceId` data key) to the account.
struct ServerAccount: Codable, Identifiable, Equatable, Sendable {
    let id: UUID
    var baseURL: URL
    var instanceId: UUID
    var instanceName: String
    var userId: String
    var email: String
    var userName: String
    /// The server refused the refresh token: kept in the list, marked "Anmeldung erneuern",
    /// skipped by push registration until the next login.
    var needsReauth: Bool

    enum CodingKeys: String, CodingKey {
        case id, baseURL, instanceId, instanceName, userId, email, userName, needsReauth
    }

    /// `example.org:8443` — what the account list shows under the instance name.
    var hostLabel: String {
        guard let host = baseURL.host else { return baseURL.absoluteString }
        if let port = baseURL.port {
            return "\(host):\(port)"
        }
        return host
    }
}
