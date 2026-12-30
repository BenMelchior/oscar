import PhotosUI
import SwiftUI
import UIKit

/// Root settings page — `SettingsScreen.tsx`.
struct SettingsView: View {
    let user: User

    @Environment(SessionModel.self) private var session
    @Environment(ThemePreference.self) private var theme
    @State private var model: SettingsModel

    init(user: User, client: APIClient) {
        self.user = user
        _model = State(initialValue: SettingsModel(client: client))
    }

    private var canSubscribeNotifications: Bool {
        user.permissions.contains("alarms:subscribe_interventions")
    }

    private var canUseCalDav: Bool {
        user.permissions.contains("calendars:caldav")
    }

    var body: some View {
        @Bindable var model = model
        @Bindable var theme = theme
        List {
            Section("Einstellungen") {
                NavigationLink("Übersicht", value: SettingsRoute.dashboard)
                NavigationLink("Navigationsleiste", value: SettingsRoute.tabBar)
                if canSubscribeNotifications {
                    NavigationLink("Benachrichtigungen", value: SettingsRoute.notifications)
                }
                if canUseCalDav {
                    NavigationLink("Kalender-Apps", value: SettingsRoute.calDav)
                }
            }

            Section {
                Picker("Erscheinungsbild", selection: $theme.theme) {
                    ForEach(AppTheme.allCases) { option in
                        Text(option.label).tag(option)
                    }
                }
                .pickerStyle(.segmented)
            } header: {
                Text("Allgemein")
            } footer: {
                Text("Erscheinungsbild der App.")
            }

            Section {
                NavigationLink("Konten verwalten", value: SettingsRoute.accounts)
            } header: {
                Text("Konten")
            } footer: {
                Text("Mehrere Oscar-Server auf diesem Gerät: hinzufügen, wechseln, entfernen.")
            }

            Section {
                Button(model.isSendingTest ? "Senden…" : "Testbenachrichtigung senden") {
                    Task { await model.sendTestPush() }
                }
                .disabled(model.isSendingTest)
            } header: {
                Text("Mobile App")
            } footer: {
                Text("Sende eine Testbenachrichtigung an alle mit diesem Konto registrierten Mobilgeräte.")
            }

            Section {
                PageIntro(title: "Profil", description: Self.profileLine(user))
                    .listRowBackground(Color.clear)
                    .listRowInsets(EdgeInsets(top: 8, leading: 4, bottom: 0, trailing: 4))
            }

            emailSection
            avatarSection
            exportSection
            deleteAccountSection
            aboutSection
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .screenBackground()
        .refreshable { await session.refreshUser() }
        .task(id: user.email) { model.sync(from: user) }
        .task { await model.loadLegalLinks() }
        .onChange(of: model.selectedPhoto) { _, item in
            guard item != nil else { return }
            Task { await model.uploadSelectedPhoto(session: session) }
        }
        .confirmationDialog(
            "Konto endgültig löschen?",
            isPresented: $model.confirmingAccountDeletion,
            titleVisibility: .visible
        ) {
            Button("Konto löschen", role: .destructive) {
                Task { await model.deleteAccount(session: session) }
            }
            Button("Abbrechen", role: .cancel) {}
        } message: {
            Text("Dein Konto und deine persönlichen Daten auf diesem Server werden unwiderruflich gelöscht.")
        }
        .sheet(
            item: $model.exportedFile,
            onDismiss: { model.exportSheetDidClose() },
            content: { file in ShareSheet(items: [file.url]) }
        )
        .alert(item: $model.alert) { alert in
            Alert(title: Text(alert.title), message: Text(alert.message), dismissButton: .default(Text("OK")))
        }
    }

    private var emailSection: some View {
        @Bindable var model = model
        return Section {
            TextField("E-Mail", text: $model.email)
                .textContentType(.emailAddress)
                .keyboardType(.emailAddress)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
            Button(model.isSavingEmail ? "Speichern…" : "Speichern") {
                Task { await model.saveEmail(session: session) }
            }
            .disabled(!model.emailDirty(user: user) || !model.emailLooksValid || model.isSavingEmail)
        } header: {
            Text("E-Mail-Adresse")
        } footer: {
            Text("Die E-Mail wird für Magic Link und Code-Anmeldung verwendet.")
        }
    }

    private var exportSection: some View {
        Section {
            Button(model.isExporting ? "Wird vorbereitet…" : "Meine Daten herunterladen") {
                Task { await model.exportMyData() }
            }
            .disabled(model.isExporting)
            NavigationLink("Mein Aktivitätsprotokoll", value: SettingsRoute.auditLog)
        } header: {
            Text("Meine Daten")
        } footer: {
            Text("Alles, was dieser Server über dich speichert, als JSON-Datei zum Speichern oder Teilen.")
        }
    }

    private var deleteAccountSection: some View {
        Section {
            Button(role: .destructive) {
                model.confirmingAccountDeletion = true
            } label: {
                Text(model.isDeletingAccount ? "Löschen…" : "Konto löschen")
            }
            .disabled(model.isDeletingAccount)
        } header: {
            Text("Konto löschen")
        } footer: {
            let server = session.accountStore.activeAccount?.instanceName ?? "diesem Server"
            Text(
                "Löscht dein Konto auf dem Server „\(server)“ unwiderruflich: Name, E-Mail, Profilbild, "
                    + "Gruppenzuordnungen, Sitzungen und Geräte. Deine Rückmeldungen und Teilnahmen bleiben "
                    + "anonym erhalten, ebenso die Einsatzdaten der Feuerwehr."
            )
        }
    }

    private var avatarSection: some View {
        @Bindable var model = model
        return Section("Profilbild") {
            VStack(spacing: 16) {
                AvatarImage(hasAvatar: user.hasAvatar, version: session.avatarVersion, size: 112)
                    .overlay(
                        Circle().strokeBorder(user.hasAvatar ? Color.accentColor : Color(.separator), lineWidth: 2)
                    )
                PhotosPicker(selection: $model.selectedPhoto, matching: .images) {
                    Text("Bild auswählen").frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
                if user.hasAvatar {
                    Button("Entfernen") {
                        Task { await model.removeAvatar(session: session) }
                    }
                    .buttonStyle(.bordered)
                    .frame(maxWidth: .infinity)
                }
                if model.isUpdatingAvatar {
                    ProgressView()
                }
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 8)
        }
    }

    @ViewBuilder
    private var aboutSection: some View {
        Section("Über") {
            if let url = model.privacyURL {
                Link("Datenschutz", destination: url)
            }
            if let url = model.imprintURL {
                Link("Impressum", destination: url)
            }
            if let url = AppConfig.sourceCodeURL {
                Link(destination: url) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Quellcode")
                        Text(verbatim: "Oscar ist Open Source (AGPL-3.0)")
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                }
            }
        }
    }

    static func profileLine(_ user: User) -> String {
        user.handle.isEmpty ? user.name : "\(user.name) · @\(user.handle)"
    }
}

/// The system share sheet for a file.
private struct ShareSheet: UIViewControllerRepresentable {
    let items: [Any]

    func makeUIViewController(context _: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }

    func updateUIViewController(_: UIActivityViewController, context _: Context) {}
}
