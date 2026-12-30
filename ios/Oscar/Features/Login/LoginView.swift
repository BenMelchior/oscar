import SwiftUI

/// Passwordless login in three steps: the server ("Server prüfen" asks `/api/public/instance`
/// who it is), the email, then the 6-digit
/// code. Both are minted together and consuming one invalidates the other. Renewing an
/// account's session skips the server step. Also presented as a sheet from the account list
/// while another account is signed in.
struct LoginView: View {
    @Environment(SessionModel.self) private var session
    @State private var server = AppConfig.defaultServerURL.absoluteString
    @State private var email = ""
    @State private var code = ""

    var body: some View {
        ScrollView {
            VStack(spacing: 28) {
                LoginHero(reauth: session.login.reauthAccount)
                LoginCard(server: $server, email: $email, code: $code)
                if let demo = session.login.demo, session.login.awaitingCodeFor == nil {
                    DemoLoginCard(
                        demo: demo,
                        isSending: session.login.isSending,
                        signIn: { Task { await session.login.signInAsDemo() } }
                    )
                }
                if !session.isSignedIn {
                    SavedAccountsList()
                }
                Text("Passwortlose Anmeldung · Link und Code sind 15 Minuten gültig.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }
            .padding(.horizontal, 20)
            .padding(.top, 48)
            .padding(.bottom, 32)
            .frame(maxWidth: 480)
            .frame(maxWidth: .infinity)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(Color.brandBackground.ignoresSafeArea())
        .onChange(of: session.login.awaitingCodeFor) { _, awaiting in
            if awaiting == nil {
                code = ""
            }
        }
        .onChange(of: session.login.reauthAccount, initial: true) { _, account in
            if let account {
                email = account.email
            }
        }
    }
}

private struct LoginHero: View {
    let reauth: ServerAccount?

    var body: some View {
        VStack(spacing: 14) {
            OscarLogoTile(size: 88)
            Text("Oscar")
                .font(.system(size: 36, weight: .bold, design: .rounded))
            VStack(spacing: 4) {
                if let reauth {
                    Text("Anmeldung für \(reauth.instanceName) erneuern")
                        .font(.subheadline.weight(.semibold))
                    Text("Der Server hat die gespeicherte Sitzung nicht mehr akzeptiert.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                } else {
                    Text("Feuerwehr-Dienstinformationssystem")
                        .font(.subheadline.weight(.semibold))
                    Text("Alarme, Rückmeldungen und Dienstpläne – in Echtzeit.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
            .multilineTextAlignment(.center)
        }
    }
}

private enum LoginStep {
    case server
    case email
    case code
}

private struct LoginCard: View {
    @Environment(SessionModel.self) private var session
    @Binding var server: String
    @Binding var email: String
    @Binding var code: String

    private var login: LoginFlow {
        session.login
    }

    private var step: LoginStep {
        if login.awaitingCodeFor != nil {
            return .code
        }
        if login.pendingServer != nil || login.isReauth {
            return .email
        }
        return .server
    }

    /// Where the email goes: the checked server, or the account being renewed.
    private var serverLabel: String? {
        if let pending = login.pendingServer {
            return "\(pending.info.name) · \(pending.url.host ?? pending.url.absoluteString)"
        }
        if let reauth = login.reauthAccount {
            return "\(reauth.instanceName) · \(reauth.hostLabel)"
        }
        return nil
    }

    private var isSubmittable: Bool {
        switch step {
        case .server: !server.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        case .email: email.contains("@")
        case .code: code.count == 6
        }
    }

    private var submitTitle: String {
        switch step {
        case .server: "Server prüfen"
        case .email: "Mit E-Mail fortfahren"
        case .code: "Anmelden"
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 20) {
            switch step {
            case .server:
                ServerStep(server: $server, submit: submit)
            case .email:
                EmailStep(email: $email, serverLabel: serverLabel, isReauth: login.isReauth, submit: submit)
            case .code:
                CodeStep(email: login.awaitingCodeFor ?? email, code: $code, submit: submit)
            }

            if let errorMessage = login.errorMessage {
                Label(errorMessage, systemImage: "exclamationmark.circle.fill")
                    .font(.footnote)
                    .foregroundStyle(.red)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 10)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Color.red.opacity(0.1), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            }

            Button(action: submit) {
                if login.isSending {
                    ProgressView().tint(.white)
                } else {
                    Text(submitTitle)
                }
            }
            .buttonStyle(BrandButtonStyle())
            .disabled(login.isSending || !isSubmittable)

            secondaryAction
        }
        .padding(20)
        .card()
    }

    @ViewBuilder
    private var secondaryAction: some View {
        switch step {
        case .server:
            EmptyView()
        case .email:
            if login.pendingServer != nil {
                footnoteButton("Anderen Server verwenden") { login.resetServer() }
            } else if login.isReauth, !session.isSignedIn {
                footnoteButton("Anderes Konto verwenden") { session.leaveReauth() }
            }
        case .code:
            footnoteButton("Andere E-Mail verwenden") {
                code = ""
                login.resetCode()
            }
        }
    }

    private func footnoteButton(_ title: String, action: @escaping () -> Void) -> some View {
        Button(title, action: action)
            .font(.footnote.weight(.medium))
            .frame(maxWidth: .infinity)
            .disabled(login.isSending)
    }

    private func submit() {
        guard isSubmittable, !login.isSending else { return }
        let login = login
        Task {
            switch step {
            case .server:
                await login.checkServer(server)
            case .email:
                await login.requestCode(email: email.trimmingCharacters(in: .whitespaces))
            case .code:
                await login.verify(code: code)
            }
        }
    }
}

private struct ServerStep: View {
    @Binding var server: String
    let submit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Server").font(.title2.weight(.bold))
            Text("Gib die Adresse des Oscar-Servers deiner Feuerwehr ein.")
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
        HStack(spacing: 10) {
            Image(systemName: "server.rack")
                .foregroundStyle(.secondary)
            // `verbatim`: through LocalizedStringKey the URL is auto-linked and drawn in the accent colour.
            TextField(text: $server, prompt: Text(verbatim: "https://oscar.feuerwehr.example")) {
                Text("Server")
            }
            .textContentType(.URL)
            .keyboardType(.URL)
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .submitLabel(.continue)
            .onSubmit(submit)
        }
        .padding(.horizontal, 14)
        .frame(height: 50)
        .background(Color.brandSurfaceMuted, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }
}

private struct EmailStep: View {
    @Binding var email: String
    let serverLabel: String?
    let isReauth: Bool
    let submit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(isReauth ? "Erneut anmelden" : "Willkommen zurück").font(.title2.weight(.bold))
            if let serverLabel {
                Label(serverLabel, systemImage: "checkmark.seal.fill")
                    .font(.footnote.weight(.medium))
                    .foregroundStyle(Color.accentColor)
            }
            Text("Gib deine E-Mail ein. Wir senden dir einen Magic Link und einen 6-stelligen Code.")
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
        HStack(spacing: 10) {
            Image(systemName: "envelope")
                .foregroundStyle(.secondary)
            // `verbatim`: through LocalizedStringKey the address is auto-linked and drawn in the accent colour.
            TextField(text: $email, prompt: Text(verbatim: "name@feuerwehr.example")) {
                Text("E-Mail")
            }
            .textContentType(.emailAddress)
            .keyboardType(.emailAddress)
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .submitLabel(.continue)
            .onSubmit(submit)
        }
        .padding(.horizontal, 14)
        .frame(height: 50)
        .background(Color.brandSurfaceMuted, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }
}

private struct CodeStep: View {
    let email: String
    @Binding var code: String
    let submit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Prüfe deine E-Mails").font(.title2.weight(.bold))
            (Text("Wir haben einen 6-stelligen Code gesendet an ") + Text(email).fontWeight(.semibold))
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
        CodeBoxes(code: $code, submit: submit)
    }
}

/// The other signed-in servers, when the root login is shown because the active account needs
/// a new login (or was removed): one tap switches instead of signing in again.
private struct SavedAccountsList: View {
    @Environment(SessionModel.self) private var session

    private var accounts: [ServerAccount] {
        session.accountStore.accounts.filter { $0.id != session.login.reauthAccount?.id && !$0.needsReauth }
    }

    var body: some View {
        if !accounts.isEmpty {
            VStack(alignment: .leading, spacing: 12) {
                Text("Gespeicherte Konten")
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(.secondary)
                ForEach(accounts) { account in
                    Button {
                        Task { await session.switchTo(accountId: account.id) }
                    } label: {
                        HStack(spacing: 12) {
                            Image(systemName: "server.rack")
                                .foregroundStyle(.secondary)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(account.instanceName).font(.body.weight(.medium))
                                Text(verbatim: account.email).font(.footnote).foregroundStyle(.secondary)
                            }
                            Spacer(minLength: 0)
                            Image(systemName: "chevron.right")
                                .font(.footnote.weight(.semibold))
                                .foregroundStyle(.tertiary)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .disabled(session.login.isSending)
                }
            }
            .padding(20)
            .card()
        }
    }
}

/// Six digit boxes driven by one hidden text field so autofill from Messages/Mail works.
private struct CodeBoxes: View {
    @Binding var code: String
    let submit: () -> Void

    @FocusState private var focused: Bool
    private let length = 6

    var body: some View {
        ZStack {
            TextField("", text: $code)
                .textContentType(.oneTimeCode)
                .keyboardType(.numberPad)
                .focused($focused)
                .opacity(0.02)
                .frame(width: 1, height: 1)
                .onChange(of: code) { _, value in
                    let digits = String(value.filter(\.isNumber).prefix(length))
                    if digits != value {
                        code = digits
                    }
                    if digits.count == length {
                        submit()
                    }
                }

            HStack(spacing: 8) {
                ForEach(0 ..< length, id: \.self) { index in
                    digitBox(at: index)
                }
            }
            .frame(maxWidth: .infinity)
            .contentShape(Rectangle())
            .onTapGesture { focused = true }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Verifizierungscode")
        .accessibilityValue(code)
        .onAppear { focused = true }
    }

    private func digitBox(at index: Int) -> some View {
        let digits = Array(code)
        let digit = index < digits.count ? String(digits[index]) : ""
        let isActive = focused && index == min(digits.count, length - 1)
        return Text(digit)
            .font(.title2.weight(.semibold).monospacedDigit())
            .frame(width: 44, height: 52)
            .background(Color.brandSurfaceMuted, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .stroke(isActive ? Color.oscarBlue : Color.brandBorder, lineWidth: isActive ? 2 : 1)
            )
    }
}
