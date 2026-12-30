import SwiftUI

/// "Navigationsleiste": which pages sit in the bottom bar, in drag order. Every page stays
/// reachable from the logo menu.
struct TabBarSettingsView: View {
    let user: User

    @Environment(SessionModel.self) private var session
    @Environment(AppRouter.self) private var router
    @State private var model: TabBarSettingsModel

    init(user: User, client: APIClient) {
        self.user = user
        _model = State(initialValue: TabBarSettingsModel(client: client))
    }

    var body: some View {
        @Bindable var model = model
        List {
            Section {
                PageIntro(
                    title: "Navigationsleiste",
                    description: "Wähle die Seiten für die Leiste unten und ihre Reihenfolge. "
                        + "Alle Seiten bleiben über das Logo oben links erreichbar."
                )
                .listRowBackground(Color.clear)
                .listRowInsets(EdgeInsets(top: 8, leading: 4, bottom: 0, trailing: 4))
            }

            Section {
                ForEach(model.tabs) { tab in
                    barRow(tab)
                }
                .onMove { source, destination in
                    model.move(from: source, to: destination, router: router, session: session)
                }
            } header: {
                Text("In der Leiste")
            } footer: {
                Text("Ziehe an den Grifflinien, um die Reihenfolge zu ändern. Übersicht und Dienstpläne "
                    + "sind immer sichtbar.")
            }

            if !model.hiddenTabs.isEmpty {
                Section("Weitere Seiten") {
                    ForEach(model.hiddenTabs) { tab in
                        Button {
                            model.add(tab, router: router, session: session)
                        } label: {
                            HStack(spacing: 12) {
                                Image(systemName: "plus.circle.fill")
                                    .foregroundStyle(.green)
                                    .accessibilityHidden(true)
                                Label(tab.title, systemImage: tab.systemImage)
                                    .foregroundStyle(.primary)
                            }
                        }
                        .accessibilityLabel("\(tab.title) zur Leiste hinzufügen")
                        .moveDisabled(true)
                    }
                }
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .screenBackground()
        .environment(\.editMode, .constant(.active))
        .navigationTitle("Navigationsleiste")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: user) { model.sync(from: user) }
        .alert(item: $model.alert) { alert in
            Alert(title: Text(alert.title), message: Text(alert.message), dismissButton: .default(Text("OK")))
        }
    }

    private func barRow(_ tab: AppTab) -> some View {
        HStack(spacing: 12) {
            if tab.isRequired {
                Image(systemName: "lock.fill")
                    .foregroundStyle(.secondary)
                    .frame(width: 22)
                    .accessibilityHidden(true)
            } else {
                Button {
                    model.remove(tab, router: router, session: session)
                } label: {
                    Image(systemName: "minus.circle.fill")
                        .foregroundStyle(.red)
                        .frame(width: 22)
                }
                .buttonStyle(.borderless)
            }
            Label(tab.title, systemImage: tab.systemImage)
            Spacer(minLength: 0)
            if tab.isRequired {
                Text("immer sichtbar")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
        // One element named after the page: the system names the reorder handle after the row
        // ("Reorder Kalender", not "Reorder Kalender aus der Leiste entfernen"), and removing
        // becomes a VoiceOver action.
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(tab.title)
        .accessibilityValue(tab.isRequired ? "immer sichtbar" : "")
        .accessibilityActions {
            if !tab.isRequired {
                Button("Aus der Leiste entfernen") {
                    model.remove(tab, router: router, session: session)
                }
            }
        }
    }
}
