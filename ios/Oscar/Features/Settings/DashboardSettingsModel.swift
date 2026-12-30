import Foundation
import Observation

/// Widget visibility and order persist immediately; hours and calendar window sit
/// behind dirty-gated Speichern buttons — `DashboardSettingsScreen.tsx`.
@MainActor
@Observable
final class DashboardSettingsModel {
    private(set) var widgets: [OverviewDashboardWidget] = OverviewDashboard.defaultWidgets()
    var calendarMode: CalendarWindowMode = .days
    var calendarDays = ""
    var calendarEvents = ""
    var recentHours = ""
    private(set) var rostersExpanded = false
    var alert: AlertMessage?
    private(set) var isSavingWidgets = false
    private(set) var isSavingHours = false
    private(set) var isSavingRostersExpanded = false
    private(set) var isSavingCalendar = false

    private let client: APIClient

    init(client: APIClient) {
        self.client = client
    }
    private var syncedUser: User?
    private var widgetSave: Task<Void, Never>?
    private var widgetGeneration = 0

    func sync(from user: User) {
        guard user != syncedUser else { return }
        syncedUser = user
        widgets = user.overviewDashboardWidgets
        calendarMode = user.overviewCalendarWindowMode
        calendarDays = String(user.overviewCalendarWindowDays)
        calendarEvents = String(user.overviewCalendarWindowEvents)
        recentHours = String(user.recentInterventionsHours)
        rostersExpanded = user.overviewRostersExpanded
    }

    var clampedDays: Int {
        OverviewDashboard.clamp(
            Int(calendarDays),
            to: OverviewDashboard.calendarWindowDaysRange,
            default: OverviewDashboard.defaultCalendarWindowDays
        )
    }

    var clampedEvents: Int {
        OverviewDashboard.clamp(
            Int(calendarEvents),
            to: OverviewDashboard.calendarWindowEventsRange,
            default: OverviewDashboard.defaultCalendarWindowEvents
        )
    }

    var clampedHours: Int {
        OverviewDashboard.clamp(
            Int(recentHours),
            to: OverviewDashboard.recentInterventionsHoursRange,
            default: OverviewDashboard.defaultRecentInterventionsHours
        )
    }

    func calendarDirty(user: User) -> Bool {
        calendarMode != user.overviewCalendarWindowMode
            || clampedDays != user.overviewCalendarWindowDays
            || clampedEvents != user.overviewCalendarWindowEvents
    }

    func hoursDirty(user: User) -> Bool {
        clampedHours != user.recentInterventionsHours
    }

    /// A switch, so it saves on change; a failed save flips it back to the stored value.
    func saveRostersExpanded(_ expanded: Bool, user: User, session: SessionModel) async {
        rostersExpanded = expanded
        guard expanded != user.overviewRostersExpanded else { return }
        isSavingRostersExpanded = true
        defer { isSavingRostersExpanded = false }
        do {
            let updated = try await client.patchPreferences(
                PatchUserPreferencesRequest(overviewRostersExpanded: expanded)
            )
            session.apply(user: updated)
            sync(from: updated)
        } catch {
            rostersExpanded = user.overviewRostersExpanded
            guard !Task.isCancelled else { return }
            alert = AlertMessage(title: "Fehler", message: APIError.describe(error))
        }
    }

    func setVisible(_ id: OverviewDashboardWidgetId, _ visible: Bool, session: SessionModel) {
        persistWidgets(OverviewDashboard.setVisible(widgets, id: id, visible: visible), session: session)
    }

    /// `List.onMove` offsets → the moved list.
    func move(from source: IndexSet, to destination: Int, session: SessionModel) {
        var next = widgets
        next.move(fromOffsets: source, toOffset: destination)
        persistWidgets(next, session: session)
    }

    private func persistWidgets(_ next: [OverviewDashboardWidget], session: SessionModel) {
        widgets = next
        // Rapid toggles/moves overlap; a late answer to an older PATCH must not revert the
        // newer local order, so only the latest request writes its result back.
        widgetGeneration += 1
        let generation = widgetGeneration
        widgetSave?.cancel()
        widgetSave = Task {
            isSavingWidgets = true
            defer { if generation == widgetGeneration { isSavingWidgets = false } }
            await patch(
                PatchUserPreferencesRequest(overviewDashboardWidgets: next),
                session: session,
                success: nil,
                isCurrent: { [weak self] in self?.widgetGeneration == generation }
            )
        }
    }

    func saveRecentHours(session: SessionModel) async {
        isSavingHours = true
        defer { isSavingHours = false }
        await patch(
            PatchUserPreferencesRequest(recentInterventionsHours: clampedHours),
            session: session,
            success: "Einstellungen für letzte Einsätze gespeichert."
        )
    }

    func saveCalendar(session: SessionModel) async {
        isSavingCalendar = true
        defer { isSavingCalendar = false }
        await patch(
            PatchUserPreferencesRequest(
                overviewCalendarWindowMode: calendarMode,
                overviewCalendarWindowDays: clampedDays,
                overviewCalendarWindowEvents: clampedEvents
            ),
            session: session,
            success: "Kalender-Einstellungen gespeichert."
        )
    }

    private func patch(
        _ body: PatchUserPreferencesRequest,
        session: SessionModel,
        success: String?,
        isCurrent: () -> Bool = { true }
    ) async {
        do {
            let user = try await client.patchPreferences(body)
            guard isCurrent() else { return }
            session.apply(user: user)
            sync(from: user)
            if let success {
                alert = AlertMessage(title: "Gespeichert", message: success)
            }
        } catch {
            guard isCurrent(), !Task.isCancelled else { return }
            alert = AlertMessage(title: "Fehler", message: APIError.describe(error))
        }
    }
}
