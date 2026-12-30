import Foundation
import Observation
import PhotosUI
import SwiftUI
import UIKit

/// Title + text for an `.alert(item:)`.
struct AlertMessage: Identifiable, Equatable {
    let title: String
    let message: String

    var id: String {
        "\(title)\n\(message)"
    }
}

/// A file handed to the share sheet.
struct ExportedFile: Identifiable, Equatable {
    let url: URL

    var id: URL {
        url
    }
}

/// Email change, test push and avatar upload — `SettingsScreen.tsx`.
@MainActor
@Observable
final class SettingsModel {
    static let avatarMaxDimension: CGFloat = 1024

    var email = ""
    var selectedPhoto: PhotosPickerItem?
    var alert: AlertMessage?
    private(set) var isSavingEmail = false
    private(set) var isSendingTest = false
    private(set) var isUpdatingAvatar = false
    private(set) var isDeletingAccount = false
    var confirmingAccountDeletion = false
    private(set) var isExporting = false
    /// From `/api/public/instance`; nil until loaded, offline, or when the operator set none.
    private(set) var privacyURL: URL?
    private(set) var imprintURL: URL?
    /// The downloaded export, waiting in the share sheet; removed when the sheet closes.
    var exportedFile: ExportedFile?

    private let client: APIClient

    init(client: APIClient) {
        self.client = client
    }

    /// Best effort: without the links the "Über" section simply has fewer rows. Only https links
    /// are offered.
    func loadLegalLinks() async {
        guard let info = try? await client.instanceInfo() else { return }
        func https(_ raw: String) -> URL? {
            guard let url = URL(string: raw), url.scheme == "https" else { return nil }
            return url
        }
        privacyURL = https(info.privacyUrl)
        imprintURL = https(info.imprintUrl)
    }

    func sync(from user: User) {
        email = user.email ?? ""
    }

    var trimmedEmail: String {
        email.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    func emailDirty(user: User) -> Bool {
        trimmedEmail != (user.email ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// Non-empty, has an `@`, and the domain ends in `.tld` — the Expo screen's check.
    static func looksLikeEmail(_ value: String) -> Bool {
        let parts = value.split(separator: "@", maxSplits: 1, omittingEmptySubsequences: false)
        guard !value.isEmpty, parts.count == 2 else { return false }
        let domain = String(parts[1])
        return domain.range(of: #"\.[^.\s@]+$"#, options: .regularExpression) != nil
    }

    var emailLooksValid: Bool {
        Self.looksLikeEmail(trimmedEmail)
    }

    func saveEmail(session: SessionModel) async {
        isSavingEmail = true
        defer { isSavingEmail = false }
        do {
            let response = try await client.updateEmail(trimmedEmail)
            if response.sessionRevoked {
                // Every session is gone server-side; drop ours without a logout call.
                session.accountEmailDidChange(to: trimmedEmail, accountId: client.accountId)
                return
            }
            session.apply(user: response.user)
            // The address changes only once the link mailed to the new address is opened.
            alert = AlertMessage(
                title: "Bestätigung nötig",
                message: response.message ?? "Wir haben einen Bestätigungslink an die neue Adresse gesendet."
            )
        } catch {
            alert = AlertMessage(title: "Fehler", message: APIError.describe(error))
        }
    }

    /// Downloads the member's data and offers it in the share sheet. The file lives in the temp
    /// directory with file protection, only until the sheet closes.
    func exportMyData() async {
        isExporting = true
        defer { isExporting = false }
        do {
            let data = try await client.exportMyData()
            let url = FileManager.default.temporaryDirectory.appendingPathComponent("oscar-meine-daten.json")
            try data.write(to: url, options: [.atomic, .completeFileProtection])
            exportedFile = ExportedFile(url: url)
        } catch {
            alert = AlertMessage(title: "Export fehlgeschlagen", message: APIError.describe(error))
        }
    }

    func exportSheetDidClose() {
        if let url = exportedFile?.url {
            try? FileManager.default.removeItem(at: url)
        }
        exportedFile = nil
    }

    /// Deletes the account on the server, then removes it from this device. Only a successful
    /// server answer removes the local account, so a failed request leaves everything as is.
    func deleteAccount(session: SessionModel) async {
        isDeletingAccount = true
        defer { isDeletingAccount = false }
        do {
            try await client.deleteAccount()
        } catch {
            alert = AlertMessage(title: "Konto nicht gelöscht", message: APIError.describe(error))
            return
        }
        await session.removeAccount(id: client.accountId, serverAlreadyDone: true)
    }

    func sendTestPush() async {
        isSendingTest = true
        defer { isSendingTest = false }
        do {
            let result = try await client.sendTestPush()
            alert = AlertMessage(title: "Gesendet", message: Self.testPushMessage(result))
        } catch {
            alert = AlertMessage(title: "Fehler", message: APIError.describe(error))
        }
    }

    static func testPushMessage(_ result: TestPushResult) -> String {
        let unit = result.deviceCount == 1 ? "Gerät" : "Geräten"
        return "Testbenachrichtigung an \(result.sentCount) von \(result.deviceCount) \(unit) gesendet."
    }

    func uploadSelectedPhoto(session: SessionModel) async {
        guard let item = selectedPhoto else { return }
        selectedPhoto = nil
        isUpdatingAvatar = true
        defer { isUpdatingAvatar = false }
        do {
            guard let data = try await item.loadTransferable(type: Data.self),
                  let jpeg = await Self.downscaledJPEG(data, maxDimension: Self.avatarMaxDimension)
            else {
                alert = AlertMessage(title: "Fehler", message: "Upload fehlgeschlagen")
                return
            }
            let user = try await client.uploadAvatar(jpeg)
            session.apply(user: user)
            session.avatarDidChange()
        } catch {
            alert = AlertMessage(title: "Fehler", message: APIError.describe(error))
        }
    }

    func removeAvatar(session: SessionModel) async {
        isUpdatingAvatar = true
        defer { isUpdatingAvatar = false }
        do {
            try await client.deleteAvatar()
            await session.refreshUser()
            session.avatarDidChange()
        } catch {
            alert = AlertMessage(title: "Fehler", message: APIError.describe(error))
        }
    }

    /// Re-encodes the picked image as JPEG with the longer side at most `maxDimension`,
    /// off the main actor. `Data` in, `Data` out keeps the hop `Sendable`.
    nonisolated static func downscaledJPEG(_ data: Data, maxDimension: CGFloat) async -> Data? {
        await Task.detached(priority: .userInitiated) {
            guard let image = UIImage(data: data) else { return nil }
            let longest = max(image.size.width, image.size.height)
            let scale = longest > maxDimension ? maxDimension / longest : 1
            let target = CGSize(width: image.size.width * scale, height: image.size.height * scale)
            let format = UIGraphicsImageRendererFormat.default()
            format.scale = 1
            let rendered = UIGraphicsImageRenderer(size: target, format: format).image { _ in
                image.draw(in: CGRect(origin: .zero, size: target))
            }
            return rendered.jpegData(compressionQuality: 0.85)
        }.value
    }
}
