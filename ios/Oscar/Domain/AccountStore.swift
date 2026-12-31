import Foundation
import Observation

/// The signed-in servers and which one is active, persisted in a file left out of backups (see
/// `onDevice()`; tests use `UserDefaults`). No secrets: the refresh tokens live in the Keychain
/// under the account id. Pure bookkeeping — the
/// network side of adding, switching and removing is `SessionModel`'s.
@MainActor
@Observable
final class AccountStore {
    static let accountsKey = "oscar_accounts"
    static let activeAccountKey = "oscar_active_account_id"

    private(set) var accounts: [ServerAccount] = []
    private(set) var activeAccountId: UUID?

    private let defaults: UserDefaults
    /// Where the list lives on a device: a file excluded from iCloud and iTunes backups, so
    /// server addresses, emails and names are not copied off the phone. `nil` keeps it in
    /// `defaults` (tests).
    private let file: URL?

    private struct Snapshot: Codable {
        var accounts: [ServerAccount]
        var activeAccountId: String?
    }

    init(defaults: UserDefaults = .standard, file: URL? = nil) {
        self.defaults = defaults
        self.file = file
        var storedActive: String?
        if let file, let data = try? Data(contentsOf: file),
           let snapshot = try? JSONDecoder().decode(Snapshot.self, from: data) {
            accounts = snapshot.accounts
            storedActive = snapshot.activeAccountId
        } else {
            // First start with the file (or no file): read what older versions kept in
            // UserDefaults, then move it into the file.
            if let data = defaults.data(forKey: Self.accountsKey),
               let stored = try? JSONDecoder().decode([ServerAccount].self, from: data) {
                accounts = stored
            }
            storedActive = defaults.string(forKey: Self.activeAccountKey)
        }
        if let raw = storedActive, let id = UUID(uuidString: raw),
           accounts.contains(where: { $0.id == id }) {
            activeAccountId = id
        } else {
            activeAccountId = accounts.first?.id
        }
        if file != nil, !accounts.isEmpty {
            persist()
        }
    }

    /// The store the app uses: backed by a file that is left out of backups.
    static func onDevice() -> AccountStore {
        AccountStore(file: backupFreeFileURL())
    }

    private static func backupFreeFileURL() -> URL? {
        guard let base = try? FileManager.default.url(
            for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true
        ) else { return nil }
        let directory = base.appendingPathComponent("Oscar", isDirectory: true)
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return directory.appendingPathComponent("accounts.json")
    }

    var activeAccount: ServerAccount? {
        accounts.first { $0.id == activeAccountId }
    }

    var isEmpty: Bool {
        accounts.isEmpty
    }

    func account(id: UUID) -> ServerAccount? {
        accounts.first { $0.id == id }
    }

    /// The account a push with this `instanceId` belongs to.
    func account(forInstance instanceId: UUID) -> ServerAccount? {
        accounts.first { $0.instanceId == instanceId }
    }

    func account(forURL url: URL) -> ServerAccount? {
        accounts.first { $0.baseURL == url }
    }

    /// Everything but the active account, in list order — the "Konto wechseln" entries.
    var otherAccounts: [ServerAccount] {
        accounts.filter { $0.id != activeAccountId }
    }

    /// Inserts, or replaces the entry with the same `baseURL` keeping that entry's `id`.
    /// Returns what was stored.
    @discardableResult
    func upsert(_ account: ServerAccount) -> ServerAccount {
        if let index = accounts.firstIndex(where: { $0.baseURL == account.baseURL }) {
            var replacement = account
            if account.id != accounts[index].id {
                replacement = ServerAccount(
                    id: accounts[index].id,
                    baseURL: account.baseURL,
                    instanceId: account.instanceId,
                    instanceName: account.instanceName,
                    userId: account.userId,
                    email: account.email,
                    userName: account.userName,
                    needsReauth: account.needsReauth,
                    webURL: account.webURL
                )
            }
            accounts[index] = replacement
            persist()
            return replacement
        }
        accounts.append(account)
        if activeAccountId == nil {
            activeAccountId = account.id
        }
        persist()
        return account
    }

    /// Removing the active account makes the next one (or none) active.
    func remove(id: UUID) {
        accounts.removeAll { $0.id == id }
        if activeAccountId == id {
            activeAccountId = accounts.first?.id
        }
        persist()
    }

    func setActive(id: UUID) {
        guard accounts.contains(where: { $0.id == id }) else { return }
        activeAccountId = id
        persist()
    }

    func markNeedsReauth(id: UUID) {
        update(id: id) { $0.needsReauth = true }
    }

    func clearReauth(id: UUID) {
        update(id: id) { $0.needsReauth = false }
    }

    /// After an email change on the server, so the next login is prefilled with the new one.
    func setEmail(_ email: String, id: UUID) {
        update(id: id) { $0.email = email }
    }

    /// The web address a server reported for an account stored without one.
    func setWebURL(_ url: URL, id: UUID) {
        update(id: id) { $0.webURL = url }
    }

    /// The API moved (`ServerResolver.relocatedAPI`). Refused when another account already
    /// lives at `url`: there is one account per API URL.
    @discardableResult
    func setBaseURL(_ url: URL, id: UUID) -> Bool {
        guard !accounts.contains(where: { $0.baseURL == url && $0.id != id }) else { return false }
        update(id: id) { $0.baseURL = url }
        return true
    }

    /// The account of the server behind `url`, whether that is its web or its API address.
    func account(forAddress url: URL) -> ServerAccount? {
        accounts.first { $0.webURL == url || $0.baseURL == url }
    }

    private func update(id: UUID, _ change: (inout ServerAccount) -> Void) {
        guard let index = accounts.firstIndex(where: { $0.id == id }) else { return }
        change(&accounts[index])
        persist()
    }

    private func persist() {
        guard var file else {
            if let data = try? JSONEncoder().encode(accounts) {
                defaults.set(data, forKey: Self.accountsKey)
            }
            defaults.set(activeAccountId?.uuidString, forKey: Self.activeAccountKey)
            return
        }
        let snapshot = Snapshot(accounts: accounts, activeAccountId: activeAccountId?.uuidString)
        guard let data = try? JSONEncoder().encode(snapshot) else { return }
        // Readable after the first unlock: a push can arrive while the phone is locked.
        try? data.write(to: file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? file.setResourceValues(values)
        // The copy older versions left in UserDefaults (which backups include) is removed.
        defaults.removeObject(forKey: Self.accountsKey)
        defaults.removeObject(forKey: Self.activeAccountKey)
    }
}
