import SwiftUI

/// "Letzte Einsätze (n Std.)" — hides itself while loading, on error and when empty. A row
/// opens the detail only when `AlarmPermissions.canOpenIntervention` allows it.
struct RecentInterventionsCard: View {
    let state: Loadable<[RecentInterventionItem]>
    let hours: Int
    let permissions: [String]
    let onOpen: (String) -> Void

    var body: some View {
        if let items = state.value, !items.isEmpty {
            VStack(alignment: .leading, spacing: 6) {
                VStack(spacing: 0) {
                    ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                        row(item)
                        if index < items.count - 1 {
                            Divider()
                        }
                    }
                }
            }
            .dashboardSection(OverviewDashboard.recentInterventionsTitle(hours: hours))
        }
    }

    @ViewBuilder
    private func row(_ item: RecentInterventionItem) -> some View {
        if AlarmPermissions.canOpenIntervention(permissions, item: item) {
            Button {
                onOpen(item.id)
            } label: {
                rowContent(item)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        } else {
            rowContent(item)
        }
    }

    private func rowContent(_ item: RecentInterventionItem) -> some View {
        HStack(alignment: .center, spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(Self.keyword(item))
                    .font(.body.weight(.semibold))
                    .foregroundStyle(.primary)
                Text("\(Self.resource(item)) · \(item.incidentNumber)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
        }
        .padding(.vertical, 8)
    }

    static func keyword(_ item: RecentInterventionItem) -> String {
        let trimmed = item.keyword?.trimmingCharacters(in: .whitespaces) ?? ""
        return trimmed.isEmpty ? "Einsatz" : trimmed
    }

    static func resource(_ item: RecentInterventionItem) -> String {
        let trimmed = item.resourceCalled?.trimmingCharacters(in: .whitespaces) ?? ""
        return trimmed.isEmpty ? "—" : trimmed
    }
}
