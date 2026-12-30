import SwiftUI

/// "Dienstpläne" — one expandable row per unit; the roster loads on first expand.
struct RostersCard: View {
    let state: Loadable<[RosterUnit]>
    let filter: ([RosterUnit]) -> [RosterUnit]
    let rosters: [String: Loadable<UnitRosterResponse>]
    let expanded: Set<String>
    let currentUserHandle: String
    let onToggle: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            switch state {
            case .idle, .loading:
                InlineLoading()
            case let .failed(message):
                InlineError(message: message)
            case let .loaded(units):
                let shown = filter(units)
                if shown.isEmpty {
                    Text("Keine Fahrzeuge in deinen Einheiten.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                ForEach(shown) { unit in
                    RosterUnitRow(
                        unit: unit,
                        roster: rosters[unit.id] ?? .idle,
                        expanded: expanded.contains(unit.id),
                        currentUserHandle: currentUserHandle,
                        onToggle: { onToggle(unit.id) }
                    )
                }
            }
        }
        .dashboardSection("Dienstpläne")
    }
}
