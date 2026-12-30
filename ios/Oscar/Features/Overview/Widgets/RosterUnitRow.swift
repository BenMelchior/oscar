import SwiftUI

/// One unit in the overview rosters card — `RosterUnitRow` in OverviewScreen.tsx.
struct RosterUnitRow: View {
    let unit: RosterUnit
    let roster: Loadable<UnitRosterResponse>
    let expanded: Bool
    let currentUserHandle: String
    let onToggle: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Button(action: onToggle) {
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 8) {
                        Text(unit.name).font(.body.weight(.semibold)).foregroundStyle(.primary)
                        Spacer()
                        if let status = unit.currentShiftStatus {
                            StatusBadge(status: status)
                        }
                        Image(systemName: expanded ? "chevron.up" : "chevron.down")
                            .foregroundStyle(.secondary)
                    }
                    if unit.currentShiftStatus == nil {
                        Text("Keine aktive Schicht").font(.caption).foregroundStyle(.secondary)
                    }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)

            if expanded {
                Divider().padding(.top, 8)
                expandedPanel.padding(.top, 8)
            }
        }
        .padding(.top, 8)
    }

    @ViewBuilder
    private var expandedPanel: some View {
        switch roster {
        case .idle, .loading:
            ProgressView().frame(maxWidth: .infinity)
        case let .failed(message):
            InlineError(message: message)
        case let .loaded(response):
            if let current = RosterWeek.findCurrentShift(response.shifts) {
                VStack(alignment: .leading, spacing: 8) {
                    Text("\(Formatters.time(current.startAt)) – \(Formatters.time(current.endAt))")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.secondary)
                    ShiftAssignmentsList(assignments: current.assignments, currentUserHandle: currentUserHandle)
                }
            } else {
                Text("Keine aktive Schicht").font(.caption).foregroundStyle(.secondary)
            }
        }
    }
}
