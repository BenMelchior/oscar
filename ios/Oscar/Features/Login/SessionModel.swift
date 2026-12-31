import Foundation
import Observation

/// Owns auth state for the whole app: the signed-in servers (`AccountStore`), one client per
/// server (`ClientRegistry`), which server is on screen, and the login in progress (`login`).
/// `@MainActor` on the type, not per method, because everything here feeds SwiftUI.
@MainActor
@Observable
final class SessionModel {
    enum State: Equatable {
        case loading
        /// `reauth`: the server refused the active account's session — the login skips the
        /// server step and renews that account.
        case signedOut(reauth: ServerAccount?)
        case signedIn(User, ServerAccount)
    }

    private(set) var state: State = .loading {
        didSet {
            // Before any pending destination is routed, so a hidden tab is already known.
            if case let .signedIn(user, _) = state {
                router.setBarTabs(user.mobileTabBar)
            }
        }
    }

    /// Bumped after an avatar upload or removal, and on every switch, so cached avatar views reload.
    private(set) var avatarVersion = 0
    /// Bumped by every sign-in and switch: the identity of the tab subtree, so every screen model
    /// is rebuilt against the new account's client.
    private(set) var sessionGeneration = 0
    /// The active server's demo login, when it is a public demo instance: drives the banner and
    /// "Demo-Alarm auslösen". Looked up on every sign-in and switch rather than stored on
    /// `ServerAccount`, so nothing demo-related (the published code included) is persisted and
    /// a server that leaves demo mode stops showing it on the next launch.
    private(set) var activeDemo: DemoInfo?
    /// The add-server login shown on top of the signed-in app (`addServer(fromLink:)`).
    var addServerPresented = false

    let accountStore: AccountStore
    let registry: ClientRegistry
    let pushRegistrar: PushRegistrar
    let login: LoginFlow
    private let router = AppRouter.shared
    private let alarmResponseOverlay = AlarmResponseOverlayModel.shared

    private var pushTask: Task<Void, Never>?
    private var demoTask: Task<Void, Never>?
    private var restoreTask: Task<Void, Never>?
    /// Bumped by every activation, switch and removal so a superseded `me()` is dropped.
    private var activation = 0
    private let relocator: APIRelocator

    init(accountStore: AccountStore = AccountStore.onDevice(), registry: ClientRegistry = ClientRegistry()) {
        self.accountStore = accountStore
        self.registry = registry
        pushRegistrar = PushRegistrar(accountStore: accountStore, registry: registry)
        login = LoginFlow(accountStore: accountStore, registry: registry)
        let relocator = APIRelocator(accountStore: accountStore, registry: registry, pushRegistrar: pushRegistrar)
        self.relocator = relocator
        registry.onForcedSignOut = { [weak self] id in self?.handleForcedSignOut(accountId: id) }
        registry.onUnreachable = { id in relocator.serverUnreachable(accountId: id) }
        // The account on screen moved to another API address: load it again from there.
        relocator.onMoved = { [weak self] account in
            guard let self, account.id == accountStore.activeAccountId, !account.needsReauth else { return }
            await activate(account)
        }
        pushRegistrar.onAuthFailure = { [weak self] id in self?.handleForcedSignOut(accountId: id) }
        login.onSuccess = { [weak self] user, client, account in
            self?.completeLogin(user, client: client, account: account)
        }
    }

    var user: User? {
        if case let .signedIn(user, _) = state {
            return user
        }
        return nil
    }

    var account: ServerAccount? {
        if case let .signedIn(_, account) = state {
            return account
        }
        return nil
    }

    var isSignedIn: Bool {
        user != nil
    }

    /// The active account's client while signed in.
    var activeClient: APIClient? {
        account.map { registry.client(for: $0) }
    }

    // MARK: - Restore

    /// Runs once per launch; later callers await the same restore.
    func restore() async {
        if restoreTask == nil {
            restoreTask = Task { await performRestore() }
        }
        await restoreTask?.value
    }

    private func performRestore() async {
        // Single-session builds are not migrated: the token goes, the user signs in again.
        TokenStore.deleteLegacy()
        guard let account = accountStore.activeAccount else {
            enterSignedOut(reauth: nil)
            return
        }
        if account.needsReauth {
            enterSignedOut(reauth: account)
        } else {
            await activate(account)
        }
        pushRegistrar.registerEverywhere()
    }

    /// Makes `account` the one on screen and loads its user. A refused session keeps the
    /// account in the list, marked for a new login; any failure shows the login in reauth mode.
    /// Only a refusal sets the mark: an offline launch must not look like a revoked session,
    /// or the next login of this URL would skip logging the previous user out.
    private func activate(_ account: ServerAccount) async {
        activation += 1
        let current = activation
        accountStore.setActive(id: account.id)
        leaveScreen()
        state = .loading
        let client = registry.client(for: account)
        alarmResponseOverlay.attach(client: client)
        do {
            let user = try await client.me()
            guard current == activation else { return }
            avatarVersion += 1
            didSignIn(user, account: account)
        } catch {
            guard current == activation else { return }
            if case APIError.notAuthenticated = error {
                accountStore.markNeedsReauth(id: account.id)
                pushRegistrar.forget(accountId: account.id)
                var marked = account
                marked.needsReauth = true
                enterSignedOut(reauth: marked)
                return
            }
            enterSignedOut(reauth: account)
            login.fail(with: APIError.isCancellation(error) ? nil : APIError.describe(error))
        }
    }

    // MARK: - Switching

    func switchTo(accountId: UUID) async {
        guard let account = accountStore.account(id: accountId) else { return }
        if account.needsReauth {
            activation += 1
            accountStore.setActive(id: account.id)
            enterSignedOut(reauth: account)
            return
        }
        await activate(account)
    }

    /// A tapped notification: the account the push belongs to goes on screen (switching if it
    /// is not the active one), then the target is routed. Ignored when no account matches the
    /// `instanceId` — an unknown server, or a backend too old to send one.
    func handle(push userInfo: [String: String]) async {
        // A cold-start tap must not race the stored-session restore.
        await restore()
        guard let instanceId = PushRouting.instanceId(userInfo),
              let account = accountStore.account(forInstance: instanceId)
        else { return }
        if account.id == accountStore.activeAccountId, isSignedIn {
            router.handle(notificationUserInfo: userInfo)
            return
        }
        // Buffered as the pending destination, delivered by `didSignIn` after the switch (or the
        // login, when that account needs one).
        router.sessionDidChange(signedIn: false)
        router.handle(notificationUserInfo: userInfo)
        await switchTo(accountId: account.id)
    }

    // MARK: - Login

    /// Starts a login from the account list while signed in: for `account` (its server step is
    /// skipped) or, with `nil`, for a new server. The current session stays until it succeeds.
    func beginLogin(reauth account: ServerAccount?) {
        login.begin(reauth: account)
    }

    /// The add / re-login sheet was dismissed.
    func cancelLogin() {
        guard isSignedIn else { return }
        login.reset()
    }

    /// "Anderes Konto verwenden" on the reauth login: back to the server step. The account
    /// stays in the list, still marked.
    func leaveReauth() {
        guard case .signedOut = state else { return }
        login.reset()
        state = .signedOut(reauth: nil)
    }

    private func completeLogin(_ user: User, client: APIClient, account: ServerAccount) {
        addServerPresented = false
        let stored = accountStore.upsert(account)
        accountStore.setActive(id: stored.id)
        registry.adopt(client)
        // A new session, possibly another user: post the device token again.
        pushRegistrar.forget(accountId: stored.id)
        activation += 1
        leaveScreen()
        alarmResponseOverlay.attach(client: client)
        avatarVersion += 1
        didSignIn(user, account: stored)
    }

    // MARK: - Signed-in session

    /// Replaces the cached user after a preferences or profile change.
    func apply(user: User) {
        guard case let .signedIn(_, account) = state else { return }
        state = .signedIn(user, account)
    }

    func avatarDidChange() {
        avatarVersion += 1
    }

    func refreshUser() async {
        guard let client = activeClient else { return }
        if let user = try? await client.me() {
            apply(user: user)
        }
    }

    /// The server revoked every session after an email change: remember the new address for
    /// the next login, then treat it like a refused refresh.
    func accountEmailDidChange(to email: String, accountId: UUID) {
        accountStore.setEmail(email, id: accountId)
        handleForcedSignOut(accountId: accountId)
    }

    /// Header "Abmelden": the active account is removed from this device.
    func signOut() async {
        guard let id = accountStore.activeAccountId else { return }
        await removeAccount(id: id)
    }

    /// Best effort against the server (push token and logout, five seconds at most), then the
    /// local token, client and list entry go. Removing the active account puts the next one on
    /// screen, or the login when it was the last.
    ///
    /// `serverAlreadyDone` skips the push unregister and logout: the account was deleted on the
    /// server, so both would only fail against a user that no longer exists.
    func removeAccount(id: UUID, serverAlreadyDone: Bool = false) async {
        guard let account = accountStore.account(id: id) else { return }
        let wasActive = accountStore.activeAccountId == id
        if wasActive {
            activation += 1
            leaveScreen()
            login.reset()
            state = .loading
        }
        let client = registry.client(for: account)
        if !serverAlreadyDone {
            await pushRegistrar.unregister(account: account)
            await Self.bounded { await client.logout() }
        }
        await TokenStore(account: id.uuidString).clear()
        registry.drop(id: id)
        accountStore.remove(id: id)
        guard wasActive else { return }
        if let next = accountStore.activeAccount {
            await switchTo(accountId: next.id)
        } else {
            enterSignedOut(reauth: nil)
        }
    }

    /// The server refused the account's refresh token (or revoked every session). The account
    /// stays, marked for a new login; only the active one drops to the login screen.
    func handleForcedSignOut(accountId: UUID) {
        guard var account = accountStore.account(id: accountId) else { return }
        accountStore.markNeedsReauth(id: accountId)
        pushRegistrar.forget(accountId: accountId)
        if let client = registry.cachedClient(id: accountId) {
            Task { await client.clearSession() }
        }
        guard accountStore.activeAccountId == accountId, isSignedIn else { return }
        activation += 1
        account.needsReauth = true
        enterSignedOut(reauth: account)
    }

    private func didSignIn(_ user: User, account: ServerAccount) {
        sessionGeneration += 1
        state = .signedIn(user, account)
        router.sessionDidChange(signedIn: true)
        schedulePushRegistration()
        refreshAlarmResponses()
        lookUpDemo(for: account)
    }

    /// Public and unauthenticated; a failure (offline, old backend) just means no demo UI.
    /// Only trusted when the server still is the account's instance. An account stored
    /// without a web address (added by an older version, or by API address) gets the one the
    /// server reports.
    private func lookUpDemo(for account: ServerAccount) {
        let current = activation
        let client = registry.client(for: account)
        demoTask = Task { [weak self] in
            guard let info = try? await client.instanceInfo(),
                  !Task.isCancelled,
                  info.id == account.instanceId,
                  let self,
                  current == self.activation
            else { return }
            self.activeDemo = info.demo
            if account.webURL == nil, let web = info.webUrl.flatMap({ ServerURL.normalize($0) }) {
                self.accountStore.setWebURL(web, id: account.id)
            }
        }
    }

    private func enterSignedOut(reauth account: ServerAccount?) {
        leaveScreen()
        login.begin(reauth: account)
        state = .signedOut(reauth: account)
    }

    /// Whatever the previous account had on screen goes: paths, overlay, in-flight push work.
    /// The router keeps a pending destination for after the next sign-in.
    private func leaveScreen() {
        pushTask?.cancel()
        demoTask?.cancel()
        activeDemo = nil
        alarmResponseOverlay.reset()
        router.sessionDidChange(signedIn: false)
    }

    /// Reloads the open response rounds behind the full-screen overlay — on sign-in and whenever
    /// the app becomes active. The overlay itself decides which round, if any, to ask about.
    func refreshAlarmResponses() {
        guard isSignedIn else { return }
        alarmResponseOverlay.refresh()
    }

    /// 1.5 s after sign-in, like `PushNotificationRegistrar` in the Expo app. The token, once
    /// APNs hands it over, is posted to every account.
    private func schedulePushRegistration() {
        pushTask?.cancel()
        pushTask = Task {
            try? await Task.sleep(for: .milliseconds(1500))
            guard !Task.isCancelled else { return }
            await pushRegistrar.requestAndRegister()
            pushRegistrar.registerEverywhere()
        }
    }

    /// `operation`, or five seconds, whichever ends first.
    static func bounded(_ operation: @escaping @Sendable () async -> Void) async {
        await withTaskGroup(of: Void.self) { group in
            group.addTask { await operation() }
            group.addTask { try? await Task.sleep(for: .seconds(5)) }
            await group.next()
            group.cancelAll()
        }
    }
}
