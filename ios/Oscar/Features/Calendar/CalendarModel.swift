import Foundation
import Observation

/// What the editor sheet opens with: an existing event, or defaults for a new one.
struct EventEditorPresentation: Identifiable, Equatable {
    let event: CalendarEvent?
    let defaults: EventDefaults

    var id: String {
        event?.id ?? "new-\(defaults.start.timeIntervalSince1970)-\(defaults.allDay)"
    }
}

/// Month and week windows over the shared calendars — the `/calendars` page. Switching
/// view or period cancels the running load; a stale response is discarded.
@MainActor
@Observable
final class CalendarModel {
    private(set) var view: CalendarViewMode = .month
    private(set) var anchor: Date
    private(set) var data: Loadable<CalendarEventsResponse> = .idle
    private(set) var hidden: Set<String> = []
    var editor: EventEditorPresentation?
    var filterPresented = false

    private let client: APIClient
    private let calendar: Calendar
    private var loadTask: Task<Void, Never>?
    private var generation = 0

    init(client: APIClient, calendar: Calendar = .current, now: Date = Date()) {
        self.client = client
        self.calendar = calendar
        anchor = CalendarDates.startOfDay(now, calendar: calendar)
    }

    var window: DateWindow {
        CalendarDates.window(for: view, anchor: anchor, calendar: calendar)
    }

    var title: String {
        CalendarDates.formatRangeTitle(window, view: view, calendar: calendar)
    }

    var days: [Date] {
        switch view {
        case .week: CalendarDates.weekDays(from: window.start, calendar: calendar)
        case .month: CalendarDates.monthGridDays(anchor, calendar: calendar)
        }
    }

    var calendars: [CalendarListItem] {
        data.value?.calendars ?? []
    }

    var writableCalendars: [CalendarListItem] {
        calendars.filter(\.canWrite)
    }

    var canCreate: Bool {
        !writableCalendars.isEmpty
    }

    var calendarById: [String: CalendarListItem] {
        Dictionary(calendars.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
    }

    /// Hidden calendars are a local, per-session filter.
    var visibleEvents: [CalendarEvent] {
        (data.value?.events ?? []).filter { !hidden.contains($0.calendarId) }
    }

    var eventsByDay: [[CalendarEvent]] {
        CalendarLayout.dayLists(visibleEvents, days: days, calendar: calendar)
    }

    /// Today when inside the window, else the window start — the toolbar "+" day.
    func defaultCreateDay(now: Date = Date()) -> Date {
        let today = CalendarDates.startOfDay(now, calendar: calendar)
        return window.contains(today) ? today : window.start
    }

    // MARK: - Navigation

    func loadIfNeeded() {
        guard data.isIdle else { return }
        reload()
    }

    func setView(_ next: CalendarViewMode) {
        guard next != view else { return }
        view = next
        reload()
    }

    func shift(_ direction: Int) {
        anchor = switch view {
        case .week: CalendarDates.addDays(window.start, 7 * direction, calendar: calendar)
        case .month: CalendarDates.addMonths(anchor, direction, calendar: calendar)
        }
        reload()
    }

    func goToToday(now: Date = Date()) {
        anchor = CalendarDates.startOfDay(now, calendar: calendar)
        reload()
    }

    /// "+n weitere" in a month cell switches to that day's week.
    func showWeek(of day: Date) {
        anchor = CalendarDates.startOfDay(day, calendar: calendar)
        view = .week
        reload()
    }

    func toggleHidden(_ calendarId: String) {
        if hidden.contains(calendarId) {
            hidden.remove(calendarId)
        } else {
            hidden.insert(calendarId)
        }
    }

    // MARK: - Editor

    func openCreate(_ defaults: EventDefaults) {
        guard canCreate else { return }
        editor = EventEditorPresentation(event: nil, defaults: defaults)
    }

    func openEdit(_ event: CalendarEvent) {
        let defaults = CalendarDates.defaultSlot(event.startAt, calendar: calendar)
        editor = EventEditorPresentation(event: event, defaults: defaults)
    }

    // MARK: - Loading

    func reload() {
        loadTask?.cancel()
        generation += 1
        let current = generation
        let window = window
        if data.value == nil {
            data = .loading
        }
        loadTask = Task { [weak self] in
            guard let self else { return }
            let next = await Loadable.load { try await self.client.calendarEvents(from: window.start, to: window.end) }
            guard !Task.isCancelled, self.generation == current, let next else { return }
            self.data = next
        }
    }

    /// Pull-to-refresh: awaits the reload instead of returning immediately.
    func refresh() async {
        reload()
        await loadTask?.value
    }
}
