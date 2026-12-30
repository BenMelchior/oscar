import SwiftUI

struct NotificationSettingsView: View {
    let user: User

    @State private var model: NotificationSettingsModel

    init(user: User, client: APIClient) {
        self.user = user
        _model = State(initialValue: NotificationSettingsModel(client: client))
    }

    private var canSubscribe: Bool {
        user.permissions.contains("alarms:subscribe_interventions")
    }

    var body: some View {
        @Bindable var model = model
        Group {
            if !canSubscribe {
                Text("Du hast keine Berechtigung, Einsatzbenachrichtigungen zu konfigurieren.")
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .padding(16)
            } else {
                switch model.settings {
                case .idle, .loading:
                    LoadingView()
                case let .failed(message):
                    ErrorView(message: message) { Task { await model.load() } }
                case .loaded:
                    list
                }
            }
        }
        .screenBackground()
        .navigationTitle("Benachrichtigungen")
        .navigationBarTitleDisplayMode(.inline)
        .task {
            guard canSubscribe else { return }
            await model.loadIfNeeded()
        }
        .alert(item: $model.alert) { alert in
            Alert(title: Text(alert.title), message: Text(alert.message), dismissButton: .default(Text("OK")))
        }
    }

    private var list: some View {
        List {
            Section {
                PageIntro(
                    title: "Benachrichtigungen",
                    description: NotificationSettingsModel.intro(entityName: model.primaryEntityName)
                )
                .listRowBackground(Color.clear)
                .listRowInsets(EdgeInsets(top: 8, leading: 4, bottom: 0, trailing: 4))
            }

            if model.subscriptions.isEmpty {
                Section {
                    Text("Für die primäre Einheit sind noch keine Dienstpläne vorhanden.")
                        .foregroundStyle(.secondary)
                }
            } else {
                ForEach(model.subscriptions) { unit in
                    Section(unit.unitName) {
                        Toggle("Push (Mobile App)", isOn: binding(unit.unitId, \.pushEnabled))
                        Toggle("Frontend (Live-Benachrichtigung)", isOn: binding(unit.unitId, \.frontendEnabled))
                    }
                }
                Section {
                    Button(model.isSaving ? "Speichere…" : "Speichern") {
                        Task { await model.save() }
                    }
                    .frame(maxWidth: .infinity)
                    .buttonStyle(.borderedProminent)
                    .disabled(!model.isDirty || model.isSaving)
                }
                .listRowBackground(Color.clear)
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .refreshable { await model.load() }
    }

    private func binding(_ unitId: String, _ keyPath: WritableKeyPath<UnitSubscription, Bool>) -> Binding<Bool> {
        Binding(
            get: { model.subscriptions.first { $0.unitId == unitId }?[keyPath: keyPath] ?? false },
            set: { value in model.update(unitId) { $0[keyPath: keyPath] = value } }
        )
    }
}
