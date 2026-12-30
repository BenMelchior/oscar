import Foundation
import Observation

/// Data behind the dashboard widgets. Stats, recent interventions, calendars and the open
/// response rounds refetch every 60 s while the screen is visible; pull-to-refresh reloads
/// everything.
@MainActor
@Observable
final class OverviewModel {
    static let pollInterval: Duration = .seconds(60)

    private(set) var currentShift: Loadable<ShiftListItem?> = .idle
    private(set) var units: Loadable<[RosterUnit]> = .idle
    private(set) var stats: Loadable<InterventionStats> = .idle
    private(set) var recent: Loadable<[RecentInterventionItem]> = .idle
    private(set) var calendars: Loadable<OverviewCalendarsPayload> = .idle
    private(set) var openSurveys: Loadable<[OpenSurveyItem]> = .idle
    private(set) var surveyPendingId: String?
    private(set) var surveyError: String?
    private(set) var unitRosters: [String: Loadable<UnitRosterResponse>] = [:]
    /// Every open round the user is asked in, answered or not — the pinned box on top.
    private(set) var openRounds: Loadable<[PendingAlarmResponse]> = .idle
    private(set) var roundPendingId: String?
    private(set) var roundError: String?

    var expandedUnits: Set<String> = []
    var statsPeriod: InterventionStatsPeriod?

    /// Last applied `overviewRostersExpanded`; only a changed preference overrides the rows, so a
    /// collapse survives returning to the overview.
    private var seededRostersExpanded: Bool?
    /// Set while "expand every row" waits for the units to load.
    private var pendingExpandAll: User?

    private let client: APIClient

    init(client: APIClient) {
        self.client = client
    }

    func canReadAlarms(_ user: User) -> Bool {
        AlarmPermissions.canViewAlarms(user.permissions)
    }

    func canReadCalendars(_ user: User) -> Bool {
        user.permissions.contains("calendars:read")
    }

    func canViewAllRosters(_ user: User) -> Bool {
        user.permissions.contains("rosters:view_all")
    }

    func widgets(for user: User) -> [OverviewDashboardWidget] {
        OverviewDashboard.visibleWidgets(
            user.overviewDashboardWidgets,
            canReadCalendars: canReadCalendars(user),
            canReadAlarms: canReadAlarms(user)
        )
    }

    /// Widgets to render: current shift, calendar and open surveys stay hidden while loading
    /// and when there is nothing to show; a failed load still shows its error.
    func renderedWidgets(for user: User) -> [OverviewDashboardWidget] {
        widgets(for: user).filter { !isEmpty($0.id) }
    }

    private func isEmpty(_ id: OverviewDashboardWidgetId) -> Bool {
        switch id {
        case .currentShift:
            return currentShift.errorMessage == nil && (currentShift.value ?? nil) == nil
        case .calendar:
            guard calendars.errorMessage == nil else { return false }
            return calendars.value?.calendars.allSatisfy(\.events.isEmpty) ?? true
        case .activitySurveys:
            guard openSurveys.errorMessage == nil else { return false }
            return openSurveys.value?.isEmpty ?? true
        case .interventionStats, .recentInterventions, .rosters:
            return false
        }
    }

    /// Units of the user's own entities when they may see all rosters — OverviewScreen's filter.
    func filteredUnits(_ all: [RosterUnit], for user: User) -> [RosterUnit] {
        guard canViewAllRosters(user), !user.entityNames.isEmpty else { return all }
        return all.filter { unit in
            guard let entity = unit.entityName else { return false }
            return user.entityNames.contains(entity)
        }
    }

    func loadIfNeeded(user: User) async {
        guard currentShift.isIdle else {
            // Back from a pushed screen (e.g. the survey): an answer given there must show up now,
            // not on the next 60 s tick.
            async let surveysLoad: Void = loadOpenSurveys(enabled: showsSurveys(user))
            async let roundsLoad: Void = loadOpenRounds()
            _ = await (surveysLoad, roundsLoad)
            return
        }
        await loadAll(user: user)
    }

    func loadAll(user: User) async {
        if currentShift.isIdle {
            currentShift = .loading
        }
        if units.isIdle {
            units = .loading
        }
        async let shiftLoad: Void = loadCurrentShift()
        async let unitsLoad: Void = loadUnits()
        async let polledLoad: Void = loadPolled(user: user)
        async let rostersLoad: Void = reloadExpandedRosters()
        _ = await (shiftLoad, unitsLoad, polledLoad, rostersLoad)
    }

    /// Refetches stats, recent interventions and calendars every 60 s until the calling
    /// task is cancelled (the view's `.task`, i.e. while the overview is visible).
    func poll(user: User) async {
        while !Task.isCancelled {
            try? await Task.sleep(for: Self.pollInterval)
            guard !Task.isCancelled else { return }
            await loadPolled(user: user)
        }
    }

    func toggleUnit(_ id: String) {
        if expandedUnits.contains(id) {
            expandedUnits.remove(id)
        } else {
            expandedUnits.insert(id)
            if unitRosters[id] == nil {
                Task { await loadUnitRoster(id) }
            }
        }
    }

    /// The setting only picks the starting state; a tap still toggles a row for this visit.
    func seedRostersExpanded(_ expanded: Bool, user: User) {
        guard seededRostersExpanded != expanded else { return }
        seededRostersExpanded = expanded
        if expanded {
            pendingExpandAll = user
            expandAllIfPending()
        } else {
            pendingExpandAll = nil
            expandedUnits = []
        }
    }

    /// Expands every row the Dienstpläne card shows and loads their shifts, once the units are in.
    private func expandAllIfPending() {
        guard let user = pendingExpandAll, let all = units.value else { return }
        pendingExpandAll = nil
        let ids = filteredUnits(all, for: user).map(\.id)
        expandedUnits = Set(ids)
        for id in ids where unitRosters[id] == nil {
            Task { await loadUnitRoster(id) }
        }
    }

    // MARK: - Loads

    private func loadCurrentShift() async {
        if let next = await Loadable.load({ try await client.myCurrentShift() }) {
            currentShift = next
        }
    }

    private func loadUnits() async {
        if let next = await Loadable.load({ try await client.units() }) {
            units = next
            expandAllIfPending()
        }
    }

    /// The widgets on the 60 s timer.
    private func loadPolled(user: User) async {
        async let statsLoad: Void = loadStats(enabled: canReadAlarms(user))
        async let recentLoad: Void = loadRecent(enabled: canReadAlarms(user))
        async let calendarsLoad: Void = loadCalendars(enabled: canReadCalendars(user))
        async let surveysLoad: Void = loadOpenSurveys(enabled: showsSurveys(user))
        async let roundsLoad: Void = loadOpenRounds()
        _ = await (statsLoad, recentLoad, calendarsLoad, surveysLoad, roundsLoad)
    }

    /// Auth only: the list is empty for anyone outside an asked alarm group.
    private func loadOpenRounds() async {
        if let next = await Loadable.load({ try await client.pendingAlarmResponses(includeAnswered: true) }) {
            openRounds = next
        }
    }

    /// Changes the answer from the pinned box. The PUT still works while the round is open and
    /// answers 409 after; either way the list reloads. Recent rows reload too, because the answer
    /// grants or revokes their detail access.
    func respondToRound(alarmId: String, answer: AlarmResponseAnswer, user: User) async {
        roundError = nil
        roundPendingId = alarmId
        defer { roundPendingId = nil }
        do {
            _ = try await client.submitAlarmResponse(alarmId: alarmId, answer: answer)
        } catch {
            guard !APIError.isCancellation(error) else { return }
            roundError = APIError.describe(error)
        }
        await reloadAfterAnswer(user: user)
    }

    func reloadAfterAnswer(user: User) async {
        async let roundsLoad: Void = loadOpenRounds()
        async let recentLoad: Void = loadRecent(enabled: canReadAlarms(user))
        _ = await (roundsLoad, recentLoad)
    }

    private func showsSurveys(_ user: User) -> Bool {
        widgets(for: user).contains { $0.id == .activitySurveys }
    }

    private func loadOpenSurveys(enabled: Bool) async {
        guard enabled else { return }
        if openSurveys.isIdle {
            openSurveys = .loading
        }
        if let next = await Loadable.load({ try await client.openActivitySurveys() }) {
            openSurveys = next
        }
    }

    /// Inline Anmelden / Abmelden in the widget; reloads the list afterwards.
    func respondToSurvey(id: String, answer: SurveyAnswer) async {
        surveyError = nil
        surveyPendingId = id
        defer { surveyPendingId = nil }
        do {
            _ = try await client.respondToActivitySurvey(id: id, answer: answer)
            await loadOpenSurveys(enabled: true)
        } catch {
            guard !APIError.isCancellation(error) else { return }
            surveyError = APIError.describe(error)
        }
    }

    private func loadStats(enabled: Bool) async {
        guard enabled else { return }
        if stats.isIdle {
            stats = .loading
        }
        if let next = await Loadable.load({ try await client.interventionStats() }) {
            stats = next
        }
    }

    private func loadRecent(enabled: Bool) async {
        guard enabled else { return }
        if recent.isIdle {
            recent = .loading
        }
        if let next = await Loadable.load({ try await client.recentInterventions() }) {
            recent = next
        }
    }

    private func loadCalendars(enabled: Bool) async {
        guard enabled else { return }
        if calendars.isIdle {
            calendars = .loading
        }
        if let next = await Loadable.load({ try await client.overviewCalendars() }) {
            calendars = next
        }
    }

    private func loadUnitRoster(_ id: String) async {
        if unitRosters[id]?.value == nil {
            unitRosters[id] = .loading
        }
        if let next = await Loadable.load({ try await client.unitRoster(id: id) }) {
            unitRosters[id] = next
        }
    }

    private func reloadExpandedRosters() async {
        for id in expandedUnits {
            await loadUnitRoster(id)
        }
    }
}
