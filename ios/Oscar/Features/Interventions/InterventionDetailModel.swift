import Foundation
import Observation

/// Detail plus the map position. Coordinates come from the detail when present and
/// otherwise from `GET /api/alarms/{id}/location` — never from a geocoder on device.
@MainActor
@Observable
final class InterventionDetailModel {
    let alarmId: String

    private(set) var detail: Loadable<InterventionDetail> = .idle
    private(set) var coordinate: Loadable<Coordinate?> = .idle
    /// Who is coming (`GET /api/alarms/{id}/responses`). A failure here never fails the detail.
    private(set) var responses: Loadable<AlarmResponsesSummary> = .idle
    /// The caller's own answer, shown read-only. 403 for anyone outside the backup group
    /// (on-duty crew outside it included), which simply means no badge.
    private(set) var ownResponse: Loadable<AlarmResponseContext> = .idle

    private let client: APIClient

    init(alarmId: String, client: APIClient) {
        self.alarmId = alarmId
        self.client = client
    }

    func loadIfNeeded() async {
        guard detail.isIdle else { return }
        await load()
    }

    func load() async {
        if detail.value == nil {
            detail = .loading
        }
        guard let next = await Loadable.load({ try await client.intervention(id: alarmId) }) else { return }
        detail = next
        if let loaded = next.value {
            await resolveCoordinate(for: loaded)
            await loadResponses()
        }
    }

    private func loadResponses() async {
        if responses.value == nil {
            responses = .loading
        }
        if let next = await Loadable.load({ try await client.alarmResponses(alarmId: alarmId) }) {
            responses = next
        }
        if responses.value?.hasRound == true {
            await loadOwnResponse()
        }
    }

    private func loadOwnResponse() async {
        if let next = await Loadable.load({ try await client.alarmResponseContext(alarmId: alarmId) }) {
            ownResponse = next
        }
    }

    private func resolveCoordinate(for loaded: InterventionDetail) async {
        if let known = InterventionMaps.coordinate(latitude: loaded.latitude, longitude: loaded.longitude) {
            coordinate = .loaded(known)
            return
        }
        coordinate = .loading
        // A failed lookup is "no map data", not an error state — like the Expo map.
        let location = try? await client.interventionLocation(id: alarmId)
        coordinate = .loaded(InterventionMaps.coordinate(
            latitude: location?.latitude,
            longitude: location?.longitude
        ))
    }
}
