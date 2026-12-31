import Foundation

/// Follows an instance whose API moved to another address. When a request of an account does
/// not reach its server and the account knows its web address, the web app is asked (at most
/// every ten minutes per account) where the API lives now; it is followed there only when it
/// is the same instance and names the web app back (`ServerResolver.relocatedAPI`). The
/// refresh token stays in its Keychain slot, which hangs on the account id; the client and
/// the push registration are redone against the new address.
@MainActor
final class APIRelocator {
    static let checkInterval: TimeInterval = 600

    /// Called with the account as stored after its API address changed.
    var onMoved: (@MainActor (ServerAccount) async -> Void)?

    private let accountStore: AccountStore
    private let registry: ClientRegistry
    private let pushRegistrar: PushRegistrar
    private var lastCheck: [UUID: Date] = [:]

    init(accountStore: AccountStore, registry: ClientRegistry, pushRegistrar: PushRegistrar) {
        self.accountStore = accountStore
        self.registry = registry
        self.pushRegistrar = pushRegistrar
    }

    func serverUnreachable(accountId: UUID) {
        guard let account = accountStore.account(id: accountId), account.webURL != nil else { return }
        let now = Date()
        if let last = lastCheck[accountId], now.timeIntervalSince(last) < Self.checkInterval {
            return
        }
        lastCheck[accountId] = now
        Task { [weak self] in
            guard let api = await ServerResolver.relocatedAPI(of: account) else { return }
            await self?.follow(accountId: accountId, from: account.baseURL, to: api)
        }
    }

    private func follow(accountId: UUID, from old: URL, to api: URL) async {
        // Still the same entry, still at the address that failed.
        guard accountStore.account(id: accountId)?.baseURL == old,
              accountStore.setBaseURL(api, id: accountId),
              let moved = accountStore.account(id: accountId)
        else { return }
        registry.drop(id: accountId)
        pushRegistrar.forget(accountId: accountId)
        await onMoved?(moved)
        pushRegistrar.registerEverywhere()
    }
}
