import SwiftUI

@main
struct OscarApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @State private var session: SessionModel
    @State private var router = AppRouter.shared
    @State private var alarmResponseOverlay = AlarmResponseOverlayModel.shared
    @State private var theme = ThemePreference()
    @Environment(\.scenePhase) private var scenePhase

    init() {
        let session = SessionModel()
        _session = State(initialValue: session)
        // Before any APNs callback or notification tap can arrive.
        AppDelegate.session = session
    }

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(session)
                .environment(router)
                .environment(alarmResponseOverlay)
                .environment(theme)
                .preferredColorScheme(theme.colorScheme)
                .task { await session.restore() }
                .onOpenURL { url in
                    // Screen links navigate; a magic link in the URL is ignored (see AppRouter).
                    if case let .addServer(address) = DeepLink.parse(url) {
                        Task { await session.addServer(fromLink: address) }
                    } else {
                        _ = router.handle(url: url)
                    }
                }
                .onChange(of: scenePhase) { _, phase in
                    // Guards on the session itself, so a cold start without a user is a no-op.
                    if phase == .active {
                        session.refreshAlarmResponses()
                    }
                }
        }
    }
}

struct RootView: View {
    @Environment(SessionModel.self) private var session

    var body: some View {
        @Bindable var session = session
        content
            // "Add this instance" from a link while signed in: the same sheet as the "+" of
            // the account list, with the address already filled in.
            .sheet(
                isPresented: $session.addServerPresented,
                onDismiss: { session.cancelLogin() },
                content: { LoginSheet() }
            )
    }

    @ViewBuilder private var content: some View {
        switch session.state {
        case .loading:
            SplashView()
        case .signedOut:
            LoginView()
        case let .signedIn(user, account):
            MainTabView(user: user)
                .environment(\.apiClient, session.registry.client(for: account))
                // A new identity per sign-in and switch: every screen model is rebuilt against
                // the new client, so nothing of the previous server stays on screen.
                .id("\(account.id.uuidString)#\(session.sessionGeneration)")
                .safeAreaInset(edge: .top, spacing: 0) {
                    if let demo = session.activeDemo {
                        DemoBanner(text: demo.bannerText)
                    }
                }
        }
    }
}

/// The slim strip above the signed-in app while the active server is a public demo.
struct DemoBanner: View {
    let text: String

    var body: some View {
        Text(verbatim: text)
            .font(.caption.weight(.medium))
            .multilineTextAlignment(.center)
            .foregroundStyle(.white)
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .frame(maxWidth: .infinity)
            .background(Color.oscarBlue)
            .accessibilityAddTraits(.isStaticText)
    }
}
