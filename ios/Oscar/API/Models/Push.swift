import Foundation

// `POST /api/auth/me/push-token` and `/push-token/test` (handlers/auth.rs).

/// `RegisterPushTokenPayload`. The iOS token is the raw APNs device token as
/// lowercase hex; Expo tokens are rejected with 400 since the native push service.
struct RegisterPushTokenRequest: Encodable, Sendable, Equatable {
    let token: String
    let platform: String
    let appVersion: String
    let deviceName: String?

    enum CodingKeys: String, CodingKey {
        case token, platform, appVersion, deviceName
    }
}

/// Body of `DELETE /api/auth/me/push-token`.
struct UnregisterPushTokenRequest: Encodable, Sendable, Equatable {
    let token: String

    enum CodingKeys: String, CodingKey {
        case token
    }
}

/// `TestPushNotificationResult` — camelCase on the wire.
struct TestPushResult: Decodable, Sendable, Equatable {
    let deviceCount: Int
    let sentCount: Int

    enum CodingKeys: String, CodingKey {
        case deviceCount, sentCount
    }
}

/// `{ message }` acknowledgement bodies.
struct MessageResponse: Decodable, Sendable, Equatable {
    let message: String?

    enum CodingKeys: String, CodingKey {
        case message
    }
}
