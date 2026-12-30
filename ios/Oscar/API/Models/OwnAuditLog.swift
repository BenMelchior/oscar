import Foundation

// `GET /api/auth/me/audit-log` (handlers/auth.rs `my_audit_log`) — camelCase, newest first.

/// One entry of the member's own audit trail. The server leaves out the `details` payload.
struct OwnAuditLogEntry: Decodable, Sendable, Identifiable, Equatable {
    let id: String
    let action: String
    let resourceType: String?
    let ipAddress: String?
    let createdAt: Date

    enum CodingKeys: String, CodingKey {
        case id, action, resourceType, ipAddress, createdAt
    }
}

struct OwnAuditLogPage: Decodable, Sendable, Equatable {
    let items: [OwnAuditLogEntry]
    let total: Int

    enum CodingKeys: String, CodingKey {
        case items, total
    }
}
