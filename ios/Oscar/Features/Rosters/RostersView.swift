import SwiftUI

/// All units with their current shift status — `RostersScreen.tsx`.
struct RostersView: View {
    let user: User

    @Environment(SessionModel.self) private var session
    @State private var model: RostersModel

    init(user: User, client: APIClient) {
        self.user = user
        _model = State(initialValue: RostersModel(client: client))
    }

    var body: some View {
        @Bindable var model = model
        ScrollView {
            VStack(alignment: .leading, spacing: 10) {
                if model.canViewAll(user) {
                    Toggle("Alle Fahrzeuge anzeigen", isOn: $model.showAll)
                        .font(.caption.weight(.medium))
                        .foregroundStyle(.secondary)
                        .padding(.bottom, 4)
                }
                content
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
        }
        .screenBackground()
        .refreshable {
            await session.refreshUser()
            await model.load()
        }
        .task { await model.loadIfNeeded() }
    }

    @ViewBuilder
    private var content: some View {
        switch model.units {
        case .idle, .loading:
            LoadingView()
        case let .failed(message):
            ErrorView(message: message) { Task { await model.load() } }
        case .loaded:
            let units = model.filteredUnits(for: user)
            if units.isEmpty {
                Text("Keine Dienstpläne gefunden.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .card()
            } else {
                ForEach(units) { unit in
                    NavigationLink(value: Route.rosterDetail(unitId: unit.id, focusOnCurrent: true)) {
                        unitCard(unit)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    private func unitCard(_ unit: RosterUnit) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 8) {
                Text(unit.name).font(.headline).foregroundStyle(.primary)
                Spacer()
                if let status = unit.currentShiftStatus {
                    StatusBadge(status: status)
                }
                Image(systemName: "chevron.right").font(.footnote).foregroundStyle(.tertiary)
            }
            if unit.currentShiftStatus == nil {
                Text("Keine aktive Schicht").font(.caption).foregroundStyle(.secondary)
            }
        }
        .card()
    }
}
