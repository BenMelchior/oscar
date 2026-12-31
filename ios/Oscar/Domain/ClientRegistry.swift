import Foundation

/// One `APIClient` per account, kept for the whole launch so a background server's client
/// (and its in-memory access token) is ready when a push for it is tapped. Every client it
/// makes reports a refused refresh through `onForcedSignOut` with the account id.
@MainActor
final class ClientRegistry {
    /// Set by `SessionModel`; called on the main actor.
    var onForcedSignOut: (@MainActor (UUID) -> Void)?
    /// Set by `SessionModel`; called on the main actor when a client could not reach its server.
    var onUnreachable: (@MainActor (UUID) -> Void)?

    private var clients: [UUID: APIClient] = [:]

    func client(for account: ServerAccount) -> APIClient {
        if let client = clients[account.id] {
            return client
        }
        let client = makeClient(accountId: account.id, baseURL: account.baseURL)
        clients[account.id] = client
        return client
    }

    func cachedClient(id: UUID) -> APIClient? {
        clients[id]
    }

    /// A client for a login in progress — not cached until `adopt` once the login succeeded,
    /// so a failed or abandoned login leaves the account's current client alone.
    func makeClient(accountId: UUID, baseURL: URL, accessToken: String? = nil) -> APIClient {
        APIClient(
            accountId: accountId,
            baseURL: baseURL,
            accessToken: accessToken,
            forcedSignOutHandler: { [weak self] id in
                Task { @MainActor in self?.onForcedSignOut?(id) }
            },
            unreachableHandler: { [weak self] id in
                Task { @MainActor in self?.onUnreachable?(id) }
            }
        )
    }

    /// Replaces whatever was cached for the client's account (a re-login of an existing URL).
    func adopt(_ client: APIClient) {
        clients[client.accountId] = client
    }

    func drop(id: UUID) {
        clients[id] = nil
    }
}
