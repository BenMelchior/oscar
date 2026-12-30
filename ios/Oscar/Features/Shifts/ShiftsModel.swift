import Foundation
import Observation

@MainActor
@Observable
final class ShiftsModel {
    private(set) var shifts: Loadable<[ShiftListItem]> = .idle
    var expandedRows: Set<String> = []

    private let client: APIClient

    init(client: APIClient) {
        self.client = client
    }

    var blocks: [ShiftContiguousBlock] {
        ShiftBlocks.groupContiguous(shifts.value ?? [])
    }

    func loadIfNeeded() async {
        guard shifts.isIdle else { return }
        await load()
    }

    func load() async {
        if shifts.value == nil {
            shifts = .loading
        }
        if let next = await Loadable.load({ try await client.myShifts(scope: "current") }) {
            shifts = next
        }
    }

    func toggleRow(_ key: String) {
        if expandedRows.contains(key) {
            expandedRows.remove(key)
        } else {
            expandedRows.insert(key)
        }
    }
}
