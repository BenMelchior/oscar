import Foundation

/// One signed-in Oscar server. Identity is the API URL (`baseURL`): there is one account per
/// URL, and re-adding a URL re-logs that entry (same `id`, possibly another user). `webURL` is
/// the address of the web app, which is what people type and what the list shows; the API is
/// found from it (`ServerResolver`) and looked up again there should it move. `id` is also the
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
    /// `nil` for an account added by API address on a backend that does not report its web
    /// app, and for accounts stored by older versions until the server is asked again.
    var webURL: URL?

    enum CodingKeys: String, CodingKey {
        case id, baseURL, instanceId, instanceName, userId, email, userName, needsReauth, webURL
    }

    /// `example.org:8443` — what the account list shows under the instance name: the web
    /// address when it is known, else the API's.
    var hostLabel: String {
        let shown = webURL ?? baseURL
        guard let host = shown.host else { return shown.absoluteString }
        if let port = shown.port {
            return "\(host):\(port)"
        }
        return host
    }
}
