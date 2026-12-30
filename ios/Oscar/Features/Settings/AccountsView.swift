import SwiftUI

/// Einstellungen → Konten: every signed-in server. Tap switches (or renews a refused session),
/// swipe-delete removes the account from this device, "+" adds a server — the current session
/// stays signed in until the new login succeeds.
struct AccountsView: View {
    @Environment(SessionModel.self) private var session
    @State private var loginPresented = false

    private var accountStore: AccountStore {
        session.accountStore
    }

    var body: some View {
        List {
            Section {
                ForEach(accountStore.accounts) { account in
                    Button {
                        select(account)
                    } label: {
                        AccountRow(account: account, isActive: account.id == accountStore.activeAccountId)
                    }
                    .buttonStyle(.plain)
                }
                .onDelete { offsets in
                    let ids = offsets.map { accountStore.accounts[$0].id }
                    Task {
                        for id in ids {
                            await session.removeAccount(id: id)
                        }
                    }
                }
            } footer: {
                Text("Tippen wechselt das Konto. Nach links wischen entfernt es von diesem Gerät "
                    + "und meldet dieses Gerät beim Server ab.")
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .screenBackground()
        .navigationTitle("Konten")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    session.beginLogin(reauth: nil)
                    loginPresented = true
                } label: {
                    Image(systemName: "plus")
                }
                .accessibilityLabel("Server hinzufügen")
            }
        }
        .sheet(isPresented: $loginPresented, onDismiss: { session.cancelLogin() }, content: { LoginSheet() })
    }

    private func select(_ account: ServerAccount) {
        if account.needsReauth {
            session.beginLogin(reauth: account)
            loginPresented = true
        } else if account.id != accountStore.activeAccountId {
            Task { await session.switchTo(accountId: account.id) }
        }
    }
}

private struct AccountRow: View {
    let account: ServerAccount
    let isActive: Bool

    var body: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 3) {
                Text(account.instanceName)
                    .font(.body.weight(.semibold))
                Text(verbatim: account.hostLabel)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                // `verbatim`: through LocalizedStringKey the address is auto-linked and drawn in the accent colour.
                Text(verbatim: account.email)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                if account.needsReauth {
                    Text("Anmeldung erneuern")
                        .font(.system(size: 11, weight: .bold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .background(Color.orange, in: Capsule())
                        .padding(.top, 2)
                }
            }
            Spacer(minLength: 0)
            if isActive {
                Image(systemName: "checkmark")
                    .font(.body.weight(.semibold))
                    .foregroundStyle(Color.accentColor)
                    .accessibilityLabel("Aktiv")
            }
        }
        .contentShape(Rectangle())
        .padding(.vertical, 2)
    }
}

/// The login as a sheet while another account is signed in: adding a server or renewing one.
private struct LoginSheet: View {
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            LoginView()
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Button("Abbrechen") { dismiss() }
                    }
                }
        }
    }
}
