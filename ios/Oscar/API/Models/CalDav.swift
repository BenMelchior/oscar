import Foundation

// `/api/auth/me/caldav*` (handlers/caldav_access.rs, services/caldav_access.rs) — camelCase.

/// One active device. `prefix` is the first four characters of the password.
struct CalDavAppPassword: Decodable, Sendable, Identifiable, Equatable {
    let id: String
    let name: String
    let prefix: String
    let createdAt: Date
    let lastUsedAt: Date?

    enum CodingKeys: String, CodingKey {
        case id, name, prefix, createdAt, lastUsedAt
    }
}

/// `CalDavAccount`: connection details plus the active devices, newest first.
struct CalDavAccount: Decodable, Sendable, Equatable {
    let serverUrl: String
    let principalUrl: String
    let username: String
    let useSsl: Bool
    let appPasswords: [CalDavAppPassword]

    enum CodingKeys: String, CodingKey {
        case serverUrl, principalUrl, username, useSsl, appPasswords
    }
}

/// `IssuedCalDavAppPassword` — the server flattens `CalDavAppPassword` into it, so it
/// arrives as one object. `password` is plaintext and shown exactly once.
struct IssuedCalDavAppPassword: Decodable, Sendable, Equatable {
    let appPassword: CalDavAppPassword
    let password: String
    let username: String
    let serverUrl: String
    let principalUrl: String

    enum CodingKeys: String, CodingKey {
        case password, username, serverUrl, principalUrl
    }

    init(from decoder: Decoder) throws {
        appPassword = try CalDavAppPassword(from: decoder)
        let container = try decoder.container(keyedBy: CodingKeys.self)
        password = try container.decode(String.self, forKey: .password)
        username = try container.decode(String.self, forKey: .username)
        serverUrl = try container.decode(String.self, forKey: .serverUrl)
        principalUrl = try container.decode(String.self, forKey: .principalUrl)
    }
}

/// Body of `POST /app-passwords` and `POST /profile-tickets`.
struct CalDavDeviceNameRequest: Encodable, Sendable, Equatable {
    let name: String

    enum CodingKeys: String, CodingKey {
        case name
    }
}

/// `CalDavProfileTicket`: a single-use `.mobileconfig` download link, valid 10 minutes.
struct CalDavProfileTicket: Decodable, Sendable, Equatable {
    let url: String
    let expiresAt: Date

    enum CodingKeys: String, CodingKey {
        case url, expiresAt
    }
}
