import Observation
import SwiftUI

@MainActor
@Observable
final class InterventionStatsByUnitModel {
    private(set) var state: Loadable<InterventionStatsByUnitResponse> = .idle

    private let client: APIClient

    init(client: APIClient) {
        self.client = client
    }

    func load(period: InterventionStatsPeriod) async {
        state = .loading
        if let next = await Loadable.load({ try await client.interventionStatsByUnit(period: period) }) {
            state = next
        }
    }
}

/// Per-unit breakdown of one stats period — `InterventionStatsByUnitModal.tsx`.
struct InterventionStatsByUnitSheet: View {
    let period: InterventionStatsPeriod
    let canViewAll: Bool
    let entityNames: [String]

    @Environment(\.dismiss) private var dismiss
    @State private var model: InterventionStatsByUnitModel

    init(period: InterventionStatsPeriod, canViewAll: Bool, entityNames: [String], client: APIClient) {
        self.period = period
        self.canViewAll = canViewAll
        self.entityNames = entityNames
        _model = State(initialValue: InterventionStatsByUnitModel(client: client))
    }

    var body: some View {
        NavigationStack {
            content
                .screenBackground()
                .navigationTitle(period.label)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Schließen") { dismiss() }
                    }
                }
        }
        .task(id: period) { await model.load(period: period) }
    }

    @ViewBuilder
    private var content: some View {
        switch model.state {
        case .idle, .loading:
            LoadingView(text: "Wird geladen…")
        case let .failed(message):
            ErrorView(message: message) {
                Task { await model.load(period: period) }
            }
        case let .loaded(response):
            let units = InterventionStatsChart.filterUnitsByEntity(
                response.units,
                canViewAll: canViewAll,
                entityNames: entityNames
            )
            ScrollView {
                VStack(spacing: 16) {
                    Text("\(response.total) Einsätze gesamt")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    if units.isEmpty {
                        Text("Keine Fahrzeuge gefunden")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    } else {
                        PieChartView(slices: InterventionStatsChart.slices(units))
                    }
                }
                .padding(16)
            }
        }
    }
}
