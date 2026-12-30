import Foundation
import Observation

@MainActor
@Observable
final class RostersModel {
    private(set) var units: Loadable<[RosterUnit]> = .idle
    var showAll = false

    private let client: APIClient

    init(client: APIClient) {
        self.client = client
    }

    func canViewAll(_ user: User) -> Bool {
        user.permissions.contains("rosters:view_all")
    }

    /// With `rosters:view_all` the list is filtered to the user's entities unless
    /// "Alle Fahrzeuge anzeigen" is on — `RostersScreen.tsx`.
    func filteredUnits(for user: User) -> [RosterUnit] {
        let all = units.value ?? []
        guard canViewAll(user), !showAll, !user.entityNames.isEmpty else { return all }
        return all.filter { unit in
            guard let entity = unit.entityName else { return false }
            return user.entityNames.contains(entity)
        }
    }

    func loadIfNeeded() async {
        guard units.isIdle else { return }
        await load()
    }

    func load() async {
        if units.value == nil {
            units = .loading
        }
        if let next = await Loadable.load({ try await client.units() }) {
            units = next
        }
    }
}
