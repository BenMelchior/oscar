import Observation
import UIKit
import UserNotifications

/// Asks for notification permission, obtains the APNs device token and posts it to
/// `POST /api/auth/me/push-token` of **every** signed-in server as lowercase hex with
/// platform, version and device name — the phone has one token, each backend keeps its own
/// device row. Skipped on the simulator, which has no APNs.
@MainActor
@Observable
final class PushRegistrar {
    private(set) var lastError: String?
    /// Account id → the token that server has; a differing device token re-registers.
    private(set) var registered: [UUID: String] = [:]
    /// The last token APNs handed us, registered or not — what removing an account deletes.
    private var deviceToken: String?
    private var registrations: [UUID: Task<Void, Never>] = [:]

    private let accountStore: AccountStore
    private let registry: ClientRegistry
    /// A refresh the server refused while registering: `SessionModel` marks the account.
    var onAuthFailure: (@MainActor (UUID) -> Void)?

    init(accountStore: AccountStore, registry: ClientRegistry) {
        self.accountStore = accountStore
        self.registry = registry
    }

    func requestAndRegister() async {
        #if targetEnvironment(simulator)
            return
        #else
            do {
                let center = UNUserNotificationCenter.current()
                let granted = try await center.requestAuthorization(options: [.alert, .sound, .badge])
                guard granted else { return }
            } catch {
                lastError = error.localizedDescription
                return
            }
            UIApplication.shared.registerForRemoteNotifications()
        #endif
    }

    func deviceTokenReceived(_ hex: String) {
        deviceToken = hex.lowercased()
        registerEverywhere()
    }

    /// Posts the device token to every account that is not waiting for a new login and does
    /// not have this token yet. Called after restore, after every sign-in and when APNs hands
    /// out a (new) token; a no-op until the token is known.
    func registerEverywhere() {
        guard let token = deviceToken else { return }
        for account in accountStore.accounts where !account.needsReauth && registered[account.id] != token {
            register(token, for: account)
        }
    }

    private func register(_ token: String, for account: ServerAccount) {
        registrations[account.id]?.cancel()
        let client = registry.client(for: account)
        let id = account.id
        registrations[id] = Task {
            do {
                try await client.registerPushToken(RegisterPushTokenRequest(
                    token: token,
                    platform: "ios",
                    appVersion: Self.appVersion,
                    deviceName: UIDevice.current.name
                ))
                // A removal while this was in flight must not leave it marked as registered.
                guard !Task.isCancelled else { return }
                registered[id] = token
                lastError = nil
            } catch {
                guard !APIError.isCancellation(error) else { return }
                lastError = APIError.describe(error)
                if case APIError.notAuthenticated = error {
                    onAuthFailure?(id)
                }
            }
        }
    }

    /// Removing an account, while its access token may still be valid: remove this device's
    /// token from that server so a shared phone stops receiving the previous user's alarms and
    /// the next user can register it (the server never reassigns a token between accounts).
    ///
    /// Best effort and bounded: the server also drops every device of the account on logout,
    /// so a slow or failed request here must never hold up the removal itself.
    func unregister(account: ServerAccount) async {
        forget(accountId: account.id)
        guard let token = deviceToken, !account.needsReauth else { return }
        let client = registry.client(for: account)
        await withTaskGroup(of: Void.self) { group in
            group.addTask { try? await client.unregisterPushToken(token) }
            group.addTask { try? await Task.sleep(for: .seconds(5)) }
            await group.next()
            group.cancelAll()
        }
    }

    /// Forced sign-out of one account (no valid session left): only drop the local memory, so
    /// the next sign-in posts the token again instead of skipping it as already registered.
    func forget(accountId: UUID) {
        registrations[accountId]?.cancel()
        registrations[accountId] = nil
        registered[accountId] = nil
    }

    func registrationFailed(_ error: any Error) {
        lastError = error.localizedDescription
    }

    static var appVersion: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.0.0"
    }
}
