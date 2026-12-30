import Foundation
import Observation

/// Per-unit Push / Frontend switches, dirty against the saved snapshot;
/// `PUT` replaces the whole state — `NotificationSettingsScreen.tsx`.
@MainActor
@Observable
final class NotificationSettingsModel {
    private(set) var settings: Loadable<InterventionNotificationSettings> = .idle
    private(set) var subscriptions: [UnitSubscription] = []
    private(set) var saved: [UnitSubscription] = []
    private(set) var isSaving = false
    var alert: AlertMessage?

    private let client: APIClient

    init(client: APIClient) {
        self.client = client
    }

    var isDirty: Bool {
        subscriptions != saved
    }

    var primaryEntityName: String? {
        settings.value?.primaryEntityName
    }

    func loadIfNeeded() async {
        guard settings.isIdle else { return }
        await load()
    }

    func load() async {
        if settings.value == nil {
            settings = .loading
        }
        guard let next = await Loadable.load({ try await client.interventionNotificationSettings() }) else { return }
        settings = next
        if let loaded = next.value {
            subscriptions = loaded.units
            saved = loaded.units
        }
    }

    func update(_ unitId: String, _ change: (inout UnitSubscription) -> Void) {
        subscriptions = subscriptions.map { subscription in
            guard subscription.unitId == unitId else { return subscription }
            var copy = subscription
            change(&copy)
            return copy
        }
    }

    func save() async {
        isSaving = true
        defer { isSaving = false }
        do {
            let result = try await client.updateInterventionNotificationSettings(subscriptions.map(\.patch))
            settings = .loaded(result)
            subscriptions = result.units
            saved = result.units
            alert = AlertMessage(title: "Gespeichert", message: "Benachrichtigungseinstellungen wurden aktualisiert.")
        } catch {
            alert = AlertMessage(title: "Fehler", message: APIError.describe(error))
        }
    }

    static func intro(entityName: String?) -> String {
        let suffix = entityName.map { " (\($0))" } ?? ""
        return "Wähle pro Dienstplan, wie du über neue Einsätze informiert werden möchtest\(suffix)."
    }
}
