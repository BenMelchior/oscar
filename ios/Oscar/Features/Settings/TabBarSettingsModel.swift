import Foundation
import Observation

/// The bottom bar: Übersicht and Dienstpläne always, plus 0–3 optional pages, in the user's
/// order. Every change applies at once and PATCHes `mobileTabBar`; a failed save rolls back
/// to the last saved bar.
@MainActor
@Observable
final class TabBarSettingsModel {
    private(set) var tabs: [AppTab] = AppTab.allCases
    var alert: AlertMessage?
    private(set) var isSaving = false

    private let client: APIClient

    init(client: APIClient) {
        self.client = client
    }
    private var saved: [AppTab] = AppTab.allCases
    private var save: Task<Void, Never>?
    private var generation = 0

    /// Optional pages not in the bar, in menu order.
    var hiddenTabs: [AppTab] {
        AppTab.allCases.filter { !tabs.contains($0) }
    }

    func sync(from user: User) {
        guard user.mobileTabBar != saved else { return }
        saved = user.mobileTabBar
        tabs = user.mobileTabBar
    }

    /// `List.onMove` offsets → the moved bar.
    func move(from source: IndexSet, to destination: Int, router: AppRouter, session: SessionModel) {
        var next = tabs
        next.move(fromOffsets: source, toOffset: destination)
        persist(next, router: router, session: session)
    }

    func remove(_ tab: AppTab, router: AppRouter, session: SessionModel) {
        guard !tab.isRequired else { return }
        persist(tabs.filter { $0 != tab }, router: router, session: session)
    }

    func add(_ tab: AppTab, router: AppRouter, session: SessionModel) {
        guard !tabs.contains(tab), tabs.count < AppTab.maxBarCount else { return }
        persist(tabs + [tab], router: router, session: session)
    }

    private func persist(_ next: [AppTab], router: AppRouter, session: SessionModel) {
        guard next != tabs else { return }
        tabs = next
        router.setBarTabs(next)
        // Rapid moves are serialised: each PATCH waits for the previous one and a superseded
        // one is skipped, so the server ends on the newest bar. Every answer updates `saved`,
        // so a rollback goes to what the server really holds.
        generation += 1
        let current = generation
        isSaving = true
        let previous = save
        save = Task {
            await previous?.value
            guard current == generation else { return }
            defer {
                if current == generation {
                    isSaving = false
                }
            }
            do {
                let user = try await client.patchPreferences(PatchUserPreferencesRequest(mobileTabBar: next))
                saved = user.mobileTabBar
                guard current == generation else { return }
                session.apply(user: user)
                tabs = user.mobileTabBar
                router.setBarTabs(user.mobileTabBar)
            } catch {
                guard current == generation else { return }
                tabs = saved
                router.setBarTabs(saved)
                alert = AlertMessage(title: "Fehler", message: APIError.describe(error))
            }
        }
    }
}
