import SwiftUI

enum SettingsRoute: Hashable {
    case dashboard
    case tabBar
    case notifications
    case calDav
    case accounts
    case auditLog
}

/// Settings presented as a sheet from the account menu; pushes the sub-pages.
struct SettingsSheet: View {
    let user: User

    @Environment(\.dismiss) private var dismiss
    @Environment(SessionModel.self) private var session
    @Environment(\.apiClient) private var client

    var body: some View {
        NavigationStack {
            SettingsView(user: session.user ?? user, client: client)
                .navigationTitle("Einstellungen")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Fertig") { dismiss() }
                    }
                }
                .navigationDestination(for: SettingsRoute.self) { route in
                    switch route {
                    case .dashboard:
                        DashboardSettingsView(user: session.user ?? user, client: client)
                    case .tabBar:
                        TabBarSettingsView(user: session.user ?? user, client: client)
                    case .notifications:
                        NotificationSettingsView(user: session.user ?? user, client: client)
                    case .calDav:
                        CalDavSettingsView(user: session.user ?? user, client: client)
                    case .accounts:
                        AccountsView()
                    case .auditLog:
                        OwnAuditLogView(client: client)
                    }
                }
        }
    }
}
