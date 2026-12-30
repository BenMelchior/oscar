import Foundation
import Security

/// Keychain-backed token storage, one per account. Auth is passwordless: a magic link
/// plus a 6-digit code are exchanged for a short-lived access JWT and a refresh token.
/// Only the refresh token is worth persisting; the access token is kept in memory by
/// `APIClient` and re-minted on demand.
///
/// Never `UserDefaults` — it is an unencrypted plist in the app container.
actor TokenStore {
    private static let service = "lu.osc.oscar"
    /// The single-server builds stored their one token here; see `deleteLegacy`.
    private static let legacyAccount = "refresh_token"

    private let refreshTokenAccount: String

    /// `account` is the `ServerAccount` id; the Keychain item is `refresh_token:<id>`.
    init(account: String) {
        refreshTokenAccount = "refresh_token:\(account)"
    }

    func refreshToken() -> String? {
        Self.read(account: refreshTokenAccount)
    }

    func setRefreshToken(_ token: String) {
        Self.write(account: refreshTokenAccount, value: token)
    }

    func clear() {
        Self.delete(account: refreshTokenAccount)
    }

    /// Removes the token of the single-server builds. Sessions are not migrated: the user
    /// signs in again and the account gets its own item. Called once at launch.
    static func deleteLegacy() {
        delete(account: legacyAccount)
    }

    // MARK: - Keychain

    private static func baseQuery(account: String) -> [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account
        ]
    }

    private static func read(account: String) -> String? {
        var query = baseQuery(account: account)
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne

        var item: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &item) == errSecSuccess,
              let data = item as? Data,
              let value = String(data: data, encoding: .utf8)
        else { return nil }
        return value
    }

    private static func write(account: String, value: String) {
        guard let data = value.data(using: .utf8) else { return }
        let query = baseQuery(account: account)
        let attributes: [String: Any] = [
            kSecValueData as String: data,
            // Survives reboot but is not backed up to iCloud or another device.
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        ]

        let status = SecItemUpdate(query as CFDictionary, attributes as CFDictionary)
        if status == errSecItemNotFound {
            var insert = query
            insert.merge(attributes) { current, _ in current }
            SecItemAdd(insert as CFDictionary, nil)
        }
    }

    private static func delete(account: String) {
        SecItemDelete(baseQuery(account: account) as CFDictionary)
    }
}
