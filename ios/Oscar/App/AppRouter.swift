import Foundation
import Observation

/// Tab selection and one navigation path per tab. Only `barTabs` are tabs; any other page is
/// pushed as `Route.page` onto the selected tab's path. Deep links and notification taps
/// that arrive before the session is restored are buffered in `pendingDestination`.
@MainActor
@Observable
final class AppRouter {
    static let shared = AppRouter()

    var selectedTab: AppTab = .overview
    var overviewPath: [Route] = []
    var shiftsPath: [Route] = []
    var rostersPath: [Route] = []
    var interventionsPath: [Route] = []
    var calendarPath: [Route] = []
    var settingsPresented = false
    var menuPresented = false

    /// The user's `mobileTabBar`, set by `SessionModel` whenever the user changes.
    private(set) var barTabs: [AppTab] = AppTab.allCases

    private(set) var pendingDestination: Destination?
    private(set) var isSignedIn = false

    /// Bumped by an `AlarmResponse` push or `oscar://alarm-response/{id}`, which also open the
    /// intervention's detail: `MainTabView` then refreshes the response overlay on top of it,
    /// which picks the round to ask about itself.
    private(set) var alarmResponseRefreshRequests = 0

    /// Bumped after an answer that grants detail access: an `InterventionDetailView` already on
    /// screen reloads, since re-setting an identical path does not re-run its `.task`.
    private(set) var interventionDetailReloadRequests = 0

    /// Navigates for screen links. Magic links (`oscar://verify?token=…`) are ignored on purpose:
    /// any app or web page can fire a custom-scheme URL, and a link opened that way would sign
    /// the user into someone else's account. The mail carries an https link; the app takes the
    /// 6-digit code instead. Always returns nil; the type stays for existing callers.
    func handle(url: URL) -> String? {
        switch DeepLink.parse(url) {
        case .verify, .addServer:
            // `addServer` is the session's (`SessionModel.addServer(fromLink:)`), not a screen.
            return nil
        case let .destination(destination):
            navigate(to: destination)
            return nil
        case nil:
            return nil
        }
    }

    func handle(notificationUserInfo userInfo: [String: String]) {
        guard let destination = DeepLink.destination(for: PushRouting.destination(userInfo: userInfo)) else { return }
        navigate(to: destination)
    }

    func navigate(to destination: Destination) {
        guard isSignedIn else {
            pendingDestination = destination
            return
        }
        settingsPresented = false
        menuPresented = false
        switch destination {
        case .overview:
            show(.overview)
        case .interventions:
            show(.interventions)
        case let .interventionDetail(alarmId):
            show(.interventions, [.interventionDetail(alarmId: alarmId)])
        case let .rosterDetail(unitId):
            show(.rosters, [.rosterDetail(unitId: unitId, focusOnCurrent: true)])
        case let .activitySurvey(activityId):
            show(.overview, [.activitySurvey(activityId: activityId)])
        case let .alarmResponse(alarmId):
            // The detail sits under the overlay, which refreshes to ask about the round.
            show(.interventions, [.interventionDetail(alarmId: alarmId)])
            alarmResponseRefreshRequests += 1
        }
    }

    /// From the menu: a bar page selects its tab at the root; any other page is pushed.
    func open(_ tab: AppTab) {
        menuPresented = false
        if barTabs.contains(tab) {
            selectedTab = tab
            setPath([], for: tab)
        } else if currentPath.last != .page(tab) {
            currentPath.append(.page(tab))
        }
    }

    /// `routes` on top of `host`'s root: in its own tab when it is in the bar, otherwise pushed
    /// as a page onto the selected tab, so links keep working whatever the bar holds.
    private func show(_ host: AppTab, _ routes: [Route] = []) {
        if barTabs.contains(host) {
            selectedTab = host
            setPath(routes, for: host)
        } else {
            currentPath = [.page(host)] + routes
        }
    }

    /// The page on screen: the last pushed page, else the selected tab. The menu highlights it.
    var currentPage: AppTab {
        for route in currentPath.reversed() {
            if case let .page(tab) = route {
                return tab
            }
        }
        return selectedTab
    }

    func setBarTabs(_ tabs: [AppTab]) {
        guard tabs != barTabs, let first = tabs.first else { return }
        barTabs = tabs
        if !tabs.contains(selectedTab) {
            selectedTab = first
        }
    }

    func path(for tab: AppTab) -> [Route] {
        switch tab {
        case .overview: overviewPath
        case .shifts: shiftsPath
        case .rosters: rostersPath
        case .interventions: interventionsPath
        case .calendar: calendarPath
        }
    }

    func setPath(_ path: [Route], for tab: AppTab) {
        switch tab {
        case .overview: overviewPath = path
        case .shifts: shiftsPath = path
        case .rosters: rostersPath = path
        case .interventions: interventionsPath = path
        case .calendar: calendarPath = path
        }
    }

    var currentPath: [Route] {
        get { path(for: selectedTab) }
        set { setPath(newValue, for: selectedTab) }
    }

    func reloadInterventionDetail() {
        interventionDetailReloadRequests += 1
    }

    func sessionDidChange(signedIn: Bool) {
        isSignedIn = signedIn
        guard signedIn else {
            reset()
            return
        }
        if let pending = pendingDestination {
            pendingDestination = nil
            navigate(to: pending)
        }
    }

    func reset() {
        selectedTab = .overview
        overviewPath = []
        shiftsPath = []
        rostersPath = []
        interventionsPath = []
        calendarPath = []
        settingsPresented = false
        menuPresented = false
    }
}
