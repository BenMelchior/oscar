import Foundation

/// The signed-in member's own account.
extension APIClient {
    /// Deletes the signed-in member's account on the server (`DELETE /api/auth/me`, App Store
    /// guideline 5.1.1(v)). The caller removes the local account afterwards.
    func deleteAccount() async throws {
        try await requestVoid("/api/auth/me", method: "DELETE")
    }

    /// Everything the server stores about the signed-in member, as one JSON document
    /// (`GET /api/auth/me/export`, GDPR Art. 15 and 20). Returned as the raw bytes: the member
    /// saves or shares the file, the app never interprets it.
    func exportMyData() async throws -> Data {
        try await requestData("/api/auth/me/export")
    }

    /// The member's own audit entries, newest first (`GET /api/auth/me/audit-log`, GDPR Art. 15).
    func ownAuditLog(limit: Int, offset: Int) async throws -> OwnAuditLogPage {
        try await request(
            "/api/auth/me/audit-log",
            query: [
                URLQueryItem(name: "limit", value: String(limit)),
                URLQueryItem(name: "offset", value: String(offset))
            ]
        )
    }
}
