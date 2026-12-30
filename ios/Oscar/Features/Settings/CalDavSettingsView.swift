import SwiftUI

struct CalDavSettingsView: View {
    let user: User

    @Environment(\.scenePhase) private var scenePhase
    @State private var model: CalDavSettingsModel

    init(user: User, client: APIClient) {
        self.user = user
        _model = State(initialValue: CalDavSettingsModel(client: client))
    }

    private var canUseCalDav: Bool {
        user.permissions.contains("calendars:caldav")
    }

    var body: some View {
        @Bindable var model = model
        Group {
            if !canUseCalDav {
                Text("Du hast keine Berechtigung, Kalender-Apps einzurichten.")
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .padding(16)
            } else if model.isUnavailable {
                ContentUnavailableView(
                    "Kalender-Apps nicht verfügbar",
                    systemImage: "calendar.badge.exclamationmark",
                    description: Text("Auf diesem Server ist der Kalenderzugang für Kalender-Apps nicht aktiviert.")
                )
            } else {
                switch model.account {
                case .idle, .loading:
                    LoadingView()
                case let .failed(message):
                    ErrorView(message: message) { Task { await model.load() } }
                case let .loaded(account):
                    list(account)
                }
            }
        }
        .screenBackground()
        .navigationTitle("Kalender-Apps")
        .navigationBarTitleDisplayMode(.inline)
        .task {
            guard canUseCalDav else { return }
            await model.loadIfNeeded()
        }
        .onChange(of: scenePhase) { _, phase in
            // Back from Safari/Settings: the profile download added a device.
            guard phase == .active, canUseCalDav else { return }
            Task { await model.refreshIfLoaded() }
        }
        .alert("Anderes Gerät", isPresented: $model.namePromptPresented) {
            TextField("Gerätename", text: $model.newDeviceName)
            Button("Abbrechen", role: .cancel) {}
            Button("Erstellen") { Task { await model.issue() } }
                .disabled(!model.canIssue)
        } message: {
            Text("Unter diesem Namen erscheint das Gerät in der Liste, z. B. „iPad“ oder „Mac“.")
        }
        .confirmationDialog(
            model.pendingRevoke.map { "„\($0.name)“ entfernen?" } ?? "",
            isPresented: Binding(
                get: { model.pendingRevoke != nil },
                set: {
                    if !$0 {
                        model.pendingRevoke = nil
                    }
                }
            ),
            titleVisibility: .visible,
            presenting: model.pendingRevoke
        ) { password in
            Button("Entfernen", role: .destructive) {
                Task { await model.revoke(password) }
            }
            Button("Abbrechen", role: .cancel) {}
        } message: { _ in
            Text("Das Gerät kann danach nicht mehr auf die Kalender zugreifen.")
        }
        .sheet(item: Binding(
            get: { model.issued.map(IssuedSheetItem.init) },
            set: {
                if $0 == nil {
                    model.issued = nil
                }
            }
        )) { item in
            CalDavIssuedPasswordSheet(issued: item.issued) { value, sensitive in
                model.copy(value, sensitive: sensitive)
            }
        }
        .alert(item: $model.alert) { alert in
            Alert(title: Text(alert.title), message: Text(alert.message), dismissButton: .default(Text("OK")))
        }
    }

    private func list(_ account: CalDavAccount) -> some View {
        List {
            Section {
                PageIntro(
                    title: "Kalender-Apps",
                    description: "Interne Kalender in der Kalender-App deines Geräts abonnieren. "
                        + "Jedes Gerät erhält ein eigenes App-Passwort."
                )
                .listRowBackground(Color.clear)
                .listRowInsets(EdgeInsets(top: 8, leading: 4, bottom: 0, trailing: 4))
            }

            addDeviceSection

            Section {
                if account.appPasswords.isEmpty {
                    Text("Noch keine Geräte verbunden.")
                        .foregroundStyle(.secondary)
                } else {
                    ForEach(account.appPasswords) { password in
                        CalDavDeviceRow(password: password)
                            .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                                Button("Entfernen", role: .destructive) {
                                    model.pendingRevoke = password
                                }
                            }
                    }
                }
            } header: {
                Text("Verbundene Geräte")
            } footer: {
                if !account.appPasswords.isEmpty {
                    Text("Zum Entfernen nach links wischen.")
                }
            }

            Section("Zugangsdaten") {
                LabeledContent("Server") { Text(verbatim: account.serverUrl).textSelection(.enabled) }
                LabeledContent("Benutzername") { Text(verbatim: account.username).textSelection(.enabled) }
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .refreshable { await model.load() }
    }

    private var addDeviceSection: some View {
        Section {
            Button(model.isCreatingProfile ? "Profil wird erstellt…" : "Dieses iPhone einrichten") {
                Task { await model.setUpThisDevice() }
            }
            .disabled(model.isCreatingProfile)
            if model.showsProfileHint {
                Label("Einstellungen → Profil geladen → Installieren", systemImage: "info.circle")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
            Button("Anderes Gerät") { model.presentNamePrompt() }
                .disabled(model.isIssuing)
        } header: {
            Text("Gerät hinzufügen")
        } footer: {
            Text("Safari lädt ein Konfigurationsprofil, das du in den Einstellungen installierst. "
                + "Für andere Geräte wird ein Passwort einmalig angezeigt.")
        }
    }
}

/// `sheet(item:)` needs `Identifiable`; the issued password's id is the device id.
private struct IssuedSheetItem: Identifiable {
    let issued: IssuedCalDavAppPassword

    var id: String {
        issued.appPassword.id
    }
}

private struct CalDavDeviceRow: View {
    let password: CalDavAppPassword

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 6) {
                Text(password.name).font(.body.weight(.medium))
                Text(verbatim: "\(password.prefix)…")
                    .font(.footnote.monospaced())
                    .foregroundStyle(.secondary)
            }
            Text("Erstellt \(Formatters.dateTime(password.createdAt))")
                .font(.footnote)
                .foregroundStyle(.secondary)
            Text(CalDavSettingsModel.lastUsedLabel(password.lastUsedAt))
                .font(.footnote)
                .foregroundStyle(.secondary)
        }
        .padding(.vertical, 2)
    }
}

/// The one time the plaintext is visible. Closing the sheet drops it.
private struct CalDavIssuedPasswordSheet: View {
    let issued: IssuedCalDavAppPassword
    let copy: (String, Bool) -> Void

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                Section {
                    CopyRow(label: "Server", value: issued.serverUrl) { copy(issued.serverUrl, false) }
                    CopyRow(label: "Benutzername", value: issued.username) { copy(issued.username, false) }
                    CopyRow(label: "Passwort", value: issued.password, monospaced: true) {
                        copy(issued.password, true)
                    }
                } header: {
                    Text(issued.appPassword.name)
                } footer: {
                    Text("Das Passwort wird nur jetzt angezeigt. Trage die Daten in der Kalender-App "
                        + "des Geräts als CalDAV-Account ein.")
                }
            }
            .listStyle(.insetGrouped)
            .scrollContentBackground(.hidden)
            .screenBackground()
            .navigationTitle("Gerät hinzugefügt")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Fertig") { dismiss() }
                }
            }
        }
        .interactiveDismissDisabled()
    }
}

private struct CopyRow: View {
    let label: String
    let value: String
    var monospaced = false
    let onCopy: () -> Void

    @State private var copied = false

    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            VStack(alignment: .leading, spacing: 2) {
                Text(label).font(.footnote).foregroundStyle(.secondary)
                Text(verbatim: value)
                    .font(monospaced ? .body.monospaced() : .body)
                    .textSelection(.enabled)
            }
            Spacer(minLength: 8)
            Button {
                onCopy()
                copied = true
            } label: {
                Image(systemName: copied ? "checkmark" : "doc.on.doc")
            }
            .buttonStyle(.borderless)
            .accessibilityLabel("\(label) kopieren")
        }
    }
}
