import SwiftUI

/// The user's bar tabs (2–5), each with its own `NavigationStack` path held by `AppRouter` so
/// deep links and notification taps can push screens from outside the view tree. The logo opens
/// `AppMenu` with every page. The response overlay covers all of them while an open round waits
/// for the user's answer.
struct MainTabView: View {
    let user: User

    @Environment(AppRouter.self) private var router
    @Environment(AlarmResponseOverlayModel.self) private var overlay

    var body: some View {
        @Bindable var router = router
        TabView(selection: $router.selectedTab) {
            ForEach(router.barTabs) { tab in
                self.tab(tab)
            }
        }
        .overlay { AppMenu() }
        // A cover cannot present over the sheet, so settings step aside while the overlay is up.
        .sheet(isPresented: Binding(
            get: { router.settingsPresented && !overlay.isPresented },
            set: { router.settingsPresented = $0 }
        )) {
            SettingsSheet(user: user)
        }
        .fullScreenCover(isPresented: Binding(get: { overlay.isPresented }, set: { _ in })) {
            AlarmResponseOverlay()
        }
        .onChange(of: router.alarmResponseRefreshRequests) {
            overlay.refresh()
        }
    }

    private func tab(_ tab: AppTab) -> some View {
        NavigationStack(path: Binding(
            get: { router.path(for: tab) },
            set: { router.setPath($0, for: tab) }
        )) {
            TabRoot(tab: tab, user: user)
                .navigationTitle(tab.title)
                .navigationDestination(for: Route.self) { route in
                    RouteDestination(route: route, user: user)
                }
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Button {
                            router.menuPresented = true
                        } label: {
                            OscarLogoTile(size: 28)
                        }
                        .accessibilityLabel("Menü")
                    }
                    AccountMenu(user: user)
                }
        }
        .tabItem { Label(tab.title, systemImage: tab.systemImage) }
        .tag(tab)
    }
}

/// A page's root screen, as a tab or pushed as `Route.page`.
struct TabRoot: View {
    let tab: AppTab
    let user: User

    @Environment(\.apiClient) private var client

    var body: some View {
        switch tab {
        case .overview: OverviewView(user: user, client: client)
        case .shifts: ShiftsView(user: user, client: client)
        case .rosters: RostersView(user: user, client: client)
        case .interventions: InterventionListView(user: user, client: client)
        case .calendar: CalendarView(client: client)
        }
    }
}

/// Resolves a pushed `Route` to its screen.
struct RouteDestination: View {
    let route: Route
    let user: User

    @Environment(\.apiClient) private var client

    var body: some View {
        switch route {
        case let .page(tab):
            TabRoot(tab: tab, user: user)
                .navigationTitle(tab.title)
        case let .interventionDetail(alarmId):
            InterventionDetailView(alarmId: alarmId, user: user, client: client)
        case let .rosterDetail(unitId, focusOnCurrent, initialDay):
            RosterDetailView(
                unitId: unitId,
                focusOnCurrent: focusOnCurrent,
                initialDay: initialDay,
                user: user,
                client: client
            )
                // Switching roster replaces the route in place; a fresh identity gives a fresh model.
                .id(route)
        case let .activitySurvey(activityId):
            ActivitySurveyView(activityId: activityId, user: user, client: client)
        }
    }
}

/// Avatar in the navigation bar → Einstellungen / Konto wechseln / Abmelden (`HeaderProfileButton`).
/// "Abmelden" removes the active account from this device; the next account, if any, takes over.
struct AccountMenu: ToolbarContent {
    let user: User

    @Environment(AppRouter.self) private var router
    @Environment(SessionModel.self) private var session

    var body: some ToolbarContent {
        ToolbarItem(placement: .topBarTrailing) {
            Menu {
                Button("Einstellungen", systemImage: "gearshape") {
                    router.settingsPresented = true
                }
                let others = session.accountStore.otherAccounts
                if !others.isEmpty {
                    Menu("Konto wechseln", systemImage: "arrow.left.arrow.right") {
                        ForEach(others) { account in
                            Button(account.instanceName) {
                                Task { await session.switchTo(accountId: account.id) }
                            }
                        }
                    }
                }
                Button("Abmelden", systemImage: "rectangle.portrait.and.arrow.right", role: .destructive) {
                    Task { await session.signOut() }
                }
            } label: {
                AvatarImage(hasAvatar: user.hasAvatar, version: session.avatarVersion, size: 32)
            }
            .accessibilityLabel("Konto")
        }
    }
}
