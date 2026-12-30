import Foundation
import Observation

/// Week navigation over one unit's roster — `RosterDetailScreen.tsx`.
@MainActor
@Observable
final class RosterDetailModel {
    let unitId: String
    let focusOnCurrent: Bool
    /// Day carried over from the roster switcher; nil when opened from the list or a link.
    let initialDay: Date?
    /// Start of the day the screen was created — page `RosterWeek.pagerSpanDays` of the day pager.
    let pagerAnchor: Date

    private(set) var roster: Loadable<UnitRosterResponse> = .idle
    private(set) var weekStart: Date
    private(set) var selectedDay: Date
    /// Set once per load so the active shift is scrolled into view a single time.
    var pendingScrollToActive = false
    /// Rosters of the same organisation, this one included, for the title switcher. Empty when
    /// the unit has no organisation or the list could not be loaded.
    private(set) var siblings: [RosterUnit] = []

    private let client: APIClient
    private let calendar: Calendar

    init(
        unitId: String,
        focusOnCurrent: Bool,
        initialDay: Date? = nil,
        client: APIClient,
        calendar: Calendar = .current,
        now: Date = Date()
    ) {
        self.unitId = unitId
        self.client = client
        self.focusOnCurrent = focusOnCurrent
        self.initialDay = initialDay
        self.calendar = calendar
        pagerAnchor = calendar.startOfDay(for: now)
        weekStart = RosterWeek.mondayOfWeek(now, calendar: calendar)
        selectedDay = now
    }

    var weekDates: [Date] {
        RosterWeek.weekDates(from: weekStart, calendar: calendar)
    }

    var weekEnd: Date {
        RosterWeek.weekEnd(from: weekStart, calendar: calendar)
    }

    var selectedPage: Int {
        RosterWeek.page(for: selectedDay, anchor: pagerAnchor, calendar: calendar)
    }

    /// Previous week has at least one day inside the pager.
    var canGoToPreviousWeek: Bool {
        isInPagerRange(CalendarDates.addDays(weekStart, -1, calendar: calendar))
    }

    /// Next week has at least one day inside the pager.
    var canGoToNextWeek: Bool {
        isInPagerRange(CalendarDates.addDays(weekStart, 7, calendar: calendar))
    }

    func shifts(on day: Date) -> [RosterShift] {
        (roster.value?.shifts ?? []).filter { RosterWeek.shiftOverlapsDay($0, day: day, calendar: calendar) }
    }

    var dayShifts: [RosterShift] {
        shifts(on: selectedDay)
    }

    func day(forPage page: Int) -> Date {
        RosterWeek.day(forPage: page, anchor: pagerAnchor, calendar: calendar)
    }

    func isInPagerRange(_ day: Date) -> Bool {
        RosterWeek.isInPager(day, anchor: pagerAnchor, calendar: calendar)
    }

    func isSelected(_ day: Date) -> Bool {
        RosterWeek.isSameDay(day, selectedDay, calendar: calendar)
    }

    func loadIfNeeded() async {
        guard roster.isIdle else { return }
        await load()
    }

    func load(now: Date = Date()) async {
        if roster.value == nil {
            roster = .loading
        }
        if let next = await Loadable.load({ try await client.unitRoster(id: unitId) }) {
            show(next, now: now)
        }
        // After the roster is on screen, so a failing list never holds it up.
        if let entityName = roster.value?.unit.entityName, let units = try? await client.units() {
            siblings = Self.siblings(of: entityName, in: units)
        }
    }

    func show(_ next: Loadable<UnitRosterResponse>, now: Date = Date()) {
        roster = next
        applyFocus(now: now)
    }

    static func siblings(of entityName: String, in units: [RosterUnit]) -> [RosterUnit] {
        units.filter { $0.entityName == entityName }
    }

    /// Jump to the current shift's day when asked, otherwise today. A day carried over from the
    /// switcher wins, unless it is the running shift's day — then that shift is focused as usual.
    func applyFocus(now: Date = Date()) {
        var focusDay: Date?
        var hasCurrent = false
        if focusOnCurrent, let shifts = roster.value?.shifts,
           let current = RosterWeek.findCurrentShift(shifts, at: now) {
            focusDay = RosterWeek.focusDay(for: current, at: now, calendar: calendar)
            hasCurrent = true
        }
        if let initialDay, !RosterWeek.isSameDay(focusDay ?? now, initialDay, calendar: calendar) {
            select(day: initialDay)
            pendingScrollToActive = false
            return
        }
        select(day: focusDay ?? now)
        pendingScrollToActive = focusOnCurrent && hasCurrent
    }

    /// Clamped into the pager; the week card always follows the selected day.
    func select(day: Date) {
        let day = RosterWeek.clampToPager(day, anchor: pagerAnchor, calendar: calendar)
        selectedDay = day
        weekStart = RosterWeek.mondayOfWeek(day, calendar: calendar)
    }

    func select(page: Int) {
        select(day: day(forPage: page))
    }

    func goToPreviousWeek(now: Date = Date()) {
        shiftWeek(by: -7, now: now)
    }

    func goToNextWeek(now: Date = Date()) {
        shiftWeek(by: 7, now: now)
    }

    /// Today when it is inside the new week, otherwise its Monday (clamped into the pager).
    private func shiftWeek(by days: Int, now: Date) {
        let monday = CalendarDates.addDays(weekStart, days, calendar: calendar)
        let dates = RosterWeek.weekDates(from: monday, calendar: calendar)
        if dates.contains(where: { RosterWeek.isSameDay($0, now, calendar: calendar) }) {
            select(day: now)
        } else {
            select(day: monday)
        }
    }
}
