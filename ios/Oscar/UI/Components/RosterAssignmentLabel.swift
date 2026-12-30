import SwiftUI

/// Abbreviated crew member name with the barracked / professional glyphs —
/// `components/RosterAssignmentLabel.tsx`. The signed-in user is tinted.
struct RosterAssignmentLabel: View {
    enum Variant {
        case list
        case detail
    }

    let assignment: RosterAssignment
    var currentUserHandle: String?
    var variant: Variant = .list

    private var abbreviation: String {
        Formatters.abbreviateName(assignment.userDisplayName)
    }

    private var isCurrentUser: Bool {
        guard let currentUserHandle, let handle = assignment.userHandle else { return false }
        return handle.uppercased() == currentUserHandle.uppercased()
    }

    var body: some View {
        if !abbreviation.isEmpty {
            HStack(spacing: 4) {
                if assignment.isBarracked == true, assignment.asProfessional != true {
                    Image(systemName: "house.fill")
                        .accessibilityLabel("Caserné")
                }
                if assignment.asProfessional == true {
                    Image(systemName: "shield.fill")
                        .accessibilityLabel("Professionnel")
                }
                Text(abbreviation)
                    .fontWeight(isCurrentUser ? .bold : .medium)
            }
            .font(.caption)
            .foregroundStyle(nameColor)
            .padding(.horizontal, isCurrentUser ? 6 : 0)
            .padding(.vertical, isCurrentUser ? 2 : 0)
            .background(isCurrentUser ? Color.accentColor.opacity(0.12) : .clear, in: RoundedRectangle(cornerRadius: 6))
            .accessibilityLabel(assignment.userDisplayName)
        }
    }

    private var nameColor: Color {
        if isCurrentUser {
            return .accentColor
        }
        return variant == .detail ? .primary : .secondary
    }
}
