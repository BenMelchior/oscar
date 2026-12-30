import SwiftUI

/// "Aktuelle Schicht" — always shows the crew.
struct CurrentShiftCard: View {
    let state: Loadable<ShiftListItem?>
    let currentUserHandle: String

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            switch state {
            case .idle, .loading:
                InlineLoading()
            case let .failed(message):
                InlineError(message: message)
            case .loaded(nil):
                Text("Keine aktuelle Schicht.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            case let .loaded(.some(item)):
                shiftRow(item)
            }
        }
        .dashboardSection("Aktuelle Schicht")
    }

    private func shiftRow(_ item: ShiftListItem) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            VStack(alignment: .leading, spacing: 4) {
                Text(item.unit.name).font(.body.weight(.semibold))
                Text("\(Formatters.dateTime(item.shift.startAt)) – \(Formatters.dateTime(item.shift.endAt))")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Divider()
            ShiftAssignmentsList(assignments: item.shift.assignments, currentUserHandle: currentUserHandle)
        }
    }
}
