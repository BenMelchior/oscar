import Foundation
import Observation

/// The login in progress: server → email → code, against a throwaway client for the server
/// being added (or the account being renewed, whose server step is skipped). Nothing here
/// touches the signed-in session; `onSuccess` hands the user and the client to `SessionModel`.
@MainActor
@Observable
final class LoginFlow {
    /// The server a login is for once "Server prüfen" succeeded.
    struct PendingServer: Equatable, Sendable {
        /// The API.
        let url: URL
        let webURL: URL?
        let info: InstanceInfo

        /// What the login shows as the server: the web address when there is one.
        var hostLabel: String {
            let shown = webURL ?? url
            return shown.host ?? shown.absoluteString
        }
    }

    static let invalidServerURLMessage = "Ungültige Adresse. Erwartet wird z. B. oscar.feuerwehr.example"
    static let notConfirmedMessage = "Die Instanz bestätigt diese Adresse nicht. "
        + "Prüfe die Schreibweise oder frage die Administration deiner Instanz."
    static let notAnOscarServerMessage = "Kein Oscar-Server (oder zu alt)"

    private(set) var pendingServer: PendingServer?
    /// Set once `login(email:)` succeeds, so the UI can move to the code field.
    private(set) var awaitingCodeFor: String?
    /// The account this login renews (server step skipped), if any.
    private(set) var reauthAccount: ServerAccount?
    private(set) var errorMessage: String?
    private(set) var isSending = false
    /// An address handed in from outside (`oscar://add-server`): the login view puts it into
    /// the address field and checks it, then clears this.
    var requestedServer: String?
    /// The demo login of the account being renewed, looked up by `begin(reauth:)` (a new
    /// server's comes with `pendingServer`). Never persisted.
    private(set) var reauthDemo: DemoInfo?
    private var reauthDemoTask: Task<Void, Never>?

    /// Called with the signed-in user, the client that holds the session and the account to
    /// store (`id` = the client's account id).
    var onSuccess: (@MainActor (User, APIClient, ServerAccount) -> Void)?

    /// The client of the login in progress; adopted by the registry once the login succeeds.
    private var loginClient: APIClient?
    private let accountStore: AccountStore
    private let registry: ClientRegistry

    private let resolve: @Sendable (String) async throws -> ResolvedServer

    init(
        accountStore: AccountStore,
        registry: ClientRegistry,
        resolve: @escaping @Sendable (String) async throws -> ResolvedServer = { try await ServerResolver.resolve($0) }
    ) {
        self.accountStore = accountStore
        self.registry = registry
        self.resolve = resolve
    }

    var isReauth: Bool {
        reauthAccount != nil
    }

    /// The published demo login of the server this login is for; `nil` on every real server.
    var demo: DemoInfo? {
        pendingServer?.info.demo ?? (pendingServer == nil ? reauthDemo : nil)
    }

    /// Starts over: for `account` (its server step is skipped) or, with `nil`, for a new server.
    func begin(reauth account: ServerAccount?) {
        reset()
        reauthAccount = account
        if let account {
            lookUpDemo(for: account)
        }
    }

    /// Back to the server step. The account being renewed, if any, is forgotten here.
    func reset() {
        requestedServer = nil
        pendingServer = nil
        awaitingCodeFor = nil
        loginClient = nil
        errorMessage = nil
        reauthAccount = nil
        reauthDemoTask?.cancel()
        reauthDemoTask = nil
        reauthDemo = nil
    }

    /// A failure outside the flow (a refused restore) shown on the login screen.
    func fail(with message: String?) {
        errorMessage = message
    }

    /// Step one: find the API behind the address (`ServerResolver`) and ask it who it is.
    func checkServer(_ raw: String) async {
        errorMessage = nil
        isSending = true
        defer { isSending = false }
        do {
            let server = try await resolve(raw)
            awaitingCodeFor = nil
            pendingServer = PendingServer(url: server.apiURL, webURL: server.webURL, info: server.info)
            loginClient = registry.makeClient(accountId: UUID(), baseURL: server.apiURL)
        } catch ServerResolver.Failure.invalidAddress {
            errorMessage = Self.invalidServerURLMessage
        } catch ServerResolver.Failure.notConfirmed {
            errorMessage = Self.notConfirmedMessage
        } catch APIError.http(404, _) {
            errorMessage = Self.notAnOscarServerMessage
        } catch APIError.decoding {
            errorMessage = Self.notAnOscarServerMessage
        } catch {
            guard !APIError.isCancellation(error) else { return }
            errorMessage = APIError.describe(error)
        }
    }

    /// "Anderen Server verwenden": back to the server step, keeping a reauth target.
    func resetServer() {
        let account = reauthAccount
        let demo = reauthDemo
        reset()
        reauthAccount = account
        reauthDemo = demo
    }

    /// "Als Demo-Admin anmelden": the normal login, then verify with the published code, in
    /// one tap. The login call only keeps the flow honest — demo verify needs no pending code,
    /// and the per-email throttle (shared by every visitor) may answer 429, so its failure is
    /// ignored.
    func signInAsDemo() async {
        guard let demo, let client = clientForLogin() else { return }
        errorMessage = nil
        isSending = true
        defer { isSending = false }
        try? await client.login(email: demo.loginEmail)
        do {
            let user = try await client.verify(email: demo.loginEmail, code: demo.loginCode)
            await complete(user, client: client, email: demo.loginEmail)
        } catch {
            guard !APIError.isCancellation(error) else { return }
            errorMessage = APIError.describe(error)
        }
    }

    /// Renewing a demo account (the nightly reset drops every session) offers the one-tap
    /// login too. Only when the server still is the account's instance; any failure leaves it
    /// a normal reauth.
    private func lookUpDemo(for account: ServerAccount) {
        reauthDemoTask = Task { [weak self] in
            guard let info = try? await APIClient.instanceInfo(at: account.baseURL),
                  !Task.isCancelled,
                  info.id == account.instanceId,
                  let self,
                  self.reauthAccount?.id == account.id
            else { return }
            self.reauthDemo = info.demo
        }
    }

    func requestCode(email: String) async {
        guard let client = clientForLogin() else { return }
        errorMessage = nil
        isSending = true
        defer { isSending = false }
        do {
            try await client.login(email: email)
            awaitingCodeFor = email
        } catch {
            errorMessage = APIError.describe(error)
        }
    }

    func verify(code: String) async {
        guard let email = awaitingCodeFor, let client = loginClient else { return }
        errorMessage = nil
        isSending = true
        defer { isSending = false }
        do {
            let user = try await client.verify(email: email, code: code)
            await complete(user, client: client, email: email)
        } catch {
            errorMessage = APIError.describe(error)
        }
    }

    /// Back to the email step without touching the session (the pending code stays valid
    /// server-side until it expires; requesting a new one replaces it).
    func resetCode() {
        awaitingCodeFor = nil
        errorMessage = nil
    }

    /// The client of the login in progress: made by `checkServer`, or lazily for a reauth. It
    /// gets a Keychain slot of its own (a throwaway account id), so the entry it may replace
    /// keeps its token until `complete` has dealt with the old session.
    private func clientForLogin() -> APIClient? {
        if let loginClient {
            return loginClient
        }
        guard let reauthAccount else { return nil }
        let client = registry.makeClient(accountId: UUID(), baseURL: reauthAccount.baseURL)
        loginClient = client
        return client
    }

    private func complete(_ user: User, client: APIClient, email: String) async {
        let url: URL
        let webURL: URL?
        let instanceId: UUID
        let instanceName: String
        if let pendingServer {
            url = pendingServer.url
            webURL = pendingServer.webURL
            instanceId = pendingServer.info.id
            instanceName = pendingServer.info.name
        } else if let reauthAccount {
            url = reauthAccount.baseURL
            webURL = reauthAccount.webURL
            instanceId = reauthAccount.instanceId
            instanceName = reauthAccount.instanceName
        } else {
            return
        }
        // Re-adding a URL re-logs that entry: its id keeps the list row and the Keychain slot.
        let existing = accountStore.account(forURL: url)
        let accountId = existing?.id ?? UUID()
        if let existing, !existing.needsReauth, existing.userId != user.id {
            await logOutPreviousUser(of: existing)
        }
        await Self.moveRefreshToken(from: client.accountId, to: accountId)
        // The login client's access token comes along, so the account's client starts without
        // a refresh round trip (and still works until it expires should the Keychain refuse
        // the write, as a simulator build without entitlements does).
        let accessToken = await client.currentAccessToken()
        reset()
        onSuccess?(
            user,
            registry.makeClient(accountId: accountId, baseURL: url, accessToken: accessToken),
            ServerAccount(
                id: accountId,
                baseURL: url,
                instanceId: instanceId,
                instanceName: instanceName,
                userId: user.id,
                email: user.email ?? email,
                userName: user.name,
                needsReauth: false,
                // A re-login by API address keeps the web address the entry already had.
                webURL: webURL ?? existing?.webURL
            )
        )
    }

    /// Another user signed in on a server that still has a live session: end it, or the push
    /// token stays bound to the previous user (B11) until that session expires. Best effort
    /// and bounded; only the server call, so the old client never touches the Keychain while
    /// the slot changes hands. Skipped for the same user — the server's logout revokes every
    /// session of that user, the new one included.
    private func logOutPreviousUser(of account: ServerAccount) async {
        let old = registry.client(for: account)
        await SessionModel.bounded {
            try? await old.requestVoid("/api/auth/logout", method: "POST")
        }
        registry.drop(id: account.id)
    }

    /// The login client's refresh token becomes the account's; the throwaway slot goes.
    private static func moveRefreshToken(from tempId: UUID, to accountId: UUID) async {
        let temp = TokenStore(account: tempId.uuidString)
        if let token = await temp.refreshToken() {
            await TokenStore(account: accountId.uuidString).setRefreshToken(token)
        }
        await temp.clear()
    }
}
