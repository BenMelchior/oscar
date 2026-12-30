import SwiftUI

/// Position → crew rows sorted by position order — `components/ShiftAssignmentsList.tsx`.
struct ShiftAssignmentsList: View {
    let assignments: [RosterAssignment]
    var currentUserHandle: String?
    var variant: RosterAssignmentLabel.Variant = .list

    private var sorted: [RosterAssignment] {
        assignments.sorted { $0.positionOrder < $1.positionOrder }
    }

    var body: some View {
        VStack(spacing: 6) {
            ForEach(Array(sorted.enumerated()), id: \.offset) { _, assignment in
                HStack(spacing: 8) {
                    Text(assignment.positionName)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    RosterAssignmentLabel(
                        assignment: assignment,
                        currentUserHandle: currentUserHandle,
                        variant: variant
                    )
                }
            }
        }
    }
}
