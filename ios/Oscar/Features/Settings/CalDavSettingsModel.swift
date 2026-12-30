import Foundation
import Observation
import UIKit
import UniformTypeIdentifiers

/// Per-device app passwords for the phone's calendar app — `routes/user/caldav.tsx`.
/// This iPhone gets a one-tap configuration profile through a Safari ticket; any other
/// device gets a password shown exactly once.
@MainActor
@Observable
final class CalDavSettingsModel {
    /// How long a copied app password stays on the pasteboard.
    static let passwordPasteboardLifetime: TimeInterval = 120

    private(set) var account: Loadable<CalDavAccount> = .idle
    /// 503 — the server runs with CalDAV switched off.
    private(set) var isUnavailable = false
    private(set) var isCreatingProfile = false
    private(set) var isIssuing = false
    /// Set after Safari was handed the profile; the device appears once Safari downloaded it.
    private(set) var showsProfileHint = false
    /// The plaintext lives only here, and only until the sheet closes.
    var issued: IssuedCalDavAppPassword?
    var namePromptPresented = false
    var newDeviceName = ""
    var pendingRevoke: CalDavAppPassword?
    var alert: AlertMessage?

    private let client: APIClient

    init(client: APIClient) {
        self.client = client
    }

    var trimmedDeviceName: String {
        newDeviceName.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var canIssue: Bool {
        // The backend counts Unicode scalars, not grapheme clusters.
        !trimmedDeviceName.isEmpty && trimmedDeviceName.unicodeScalars.count <= 100 && !isIssuing
    }

    func loadIfNeeded() async {
        guard account.isIdle, !isUnavailable else { return }
        await load()
    }

    func load() async {
        if account.value == nil {
            account = .loading
        }
        do {
            account = try .loaded(await client.calDavAccount())
            isUnavailable = false
        } catch APIError.http(503, _) {
            isUnavailable = true
        } catch {
            guard !APIError.isCancellation(error) else { return }
            account = .failed(APIError.describe(error))
        }
    }

    /// Reloads only an already shown list — after returning from Safari and Settings.
    func refreshIfLoaded() async {
        guard account.value != nil else { return }
        await load()
    }

    func setUpThisDevice() async {
        isCreatingProfile = true
        defer { isCreatingProfile = false }
        do {
            let ticket = try await client.createCalDavProfileTicket(name: Self.thisDeviceName())
            guard let url = URL(string: ticket.url) else {
                alert = AlertMessage(title: "Fehler", message: "Ungültiger Profil-Link vom Server.")
                return
            }
            guard await UIApplication.shared.open(url) else {
                alert = AlertMessage(title: "Fehler", message: "Safari konnte nicht geöffnet werden.")
                return
            }
            showsProfileHint = true
        } catch {
            handle(error)
        }
    }

    func presentNamePrompt() {
        newDeviceName = ""
        namePromptPresented = true
    }

    func issue() async {
        guard canIssue else { return }
        isIssuing = true
        defer { isIssuing = false }
        do {
            issued = try await client.issueCalDavAppPassword(name: trimmedDeviceName)
            newDeviceName = ""
            await load()
        } catch {
            handle(error)
        }
    }

    func revoke(_ password: CalDavAppPassword) async {
        do {
            try await client.revokeCalDavAppPassword(id: password.id)
            await load()
        } catch {
            handle(error)
        }
    }

    /// The app password is marked local-only and expires, so it neither syncs to the
    /// Universal Clipboard nor lingers.
    func copy(_ value: String, sensitive: Bool = false) {
        if sensitive {
            UIPasteboard.general.setItems(
                [[UTType.plainText.identifier: value]],
                options: [
                    .localOnly: true,
                    .expirationDate: Date().addingTimeInterval(Self.passwordPasteboardLifetime)
                ]
            )
        } else {
            UIPasteboard.general.string = value
        }
    }

    private func handle(_ error: any Error) {
        guard !APIError.isCancellation(error) else { return }
        if case APIError.http(503, _) = error {
            isUnavailable = true
            return
        }
        alert = AlertMessage(title: "Fehler", message: APIError.describe(error))
    }

    /// The user-assigned device name; without the entitlement iOS 16+ reports the model ("iPhone").
    static func thisDeviceName() -> String {
        let name = UIDevice.current.name.trimmingCharacters(in: .whitespacesAndNewlines)
        return name.isEmpty ? "iPhone" : String(String.UnicodeScalarView(name.unicodeScalars.prefix(100)))
    }

    static func lastUsedLabel(_ date: Date?) -> String {
        date.map { "Zuletzt verwendet \(Formatters.dateTime($0))" } ?? "Noch nicht verwendet"
    }
}
