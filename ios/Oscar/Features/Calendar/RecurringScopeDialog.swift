import SwiftUI

/// "Wiederholenden Termin ändern | löschen" with the three scope choices —
/// `RecurringScopeDialog.tsx`, as a confirmation dialog.
struct RecurringScopeDialog: ViewModifier {
    @Binding var action: ScopeAction?
    let onChoose: (ScopeAction, EditScope) -> Void

    private var verb: String {
        action == .delete ? "löschen" : "ändern"
    }

    private var participle: String {
        action == .delete ? "gelöscht" : "geändert"
    }

    func body(content: Content) -> some View {
        // Captured now: by the time a button's action runs, SwiftUI has already reset
        // `isPresented` (and with it `action`) to dismiss the dialog.
        let current = action
        return content.confirmationDialog(
            "Wiederholenden Termin \(verb)",
            isPresented: Binding(
                get: { action != nil },
                set: {
                    if !$0 {
                        action = nil
                    }
                }
            ),
            titleVisibility: .visible
        ) {
            if let current {
                Button("Nur dieser Termin") { onChoose(current, .this) }
                Button("Dieser und alle folgenden") { onChoose(current, .following) }
                Button("Alle Termine der Serie") { onChoose(current, .all) }
            }
            Button("Abbrechen", role: .cancel) { action = nil }
        } message: {
            Text(message)
        }
    }

    private var message: String {
        var text = "Welche Termine der Serie sollen \(participle) werden?"
        if action == .save {
            text += "\n„Alle Termine\" setzt einzeln geänderte Termine der Serie zurück."
        }
        return text
    }
}

extension View {
    func recurringScopeDialog(
        action: Binding<ScopeAction?>,
        onChoose: @escaping (ScopeAction, EditScope) -> Void
    ) -> some View {
        modifier(RecurringScopeDialog(action: action, onChoose: onChoose))
    }
}
