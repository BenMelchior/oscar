import Foundation

/// Port of `mobile/src/lib/overview-dashboard.ts`.
enum OverviewDashboard {
    static let widgetOrder: [OverviewDashboardWidgetId] = [
        .currentShift, .calendar, .interventionStats, .recentInterventions, .rosters, .activitySurveys
    ]

    static let defaultRecentInterventionsHours = 2
    static let recentInterventionsHoursRange = 1 ... 48
    static let defaultCalendarWindowDays = 7
    static let calendarWindowDaysRange = 1 ... 30
    static let defaultCalendarWindowEvents = 20
    static let calendarWindowEventsRange = 1 ... 100

    static func label(_ id: OverviewDashboardWidgetId) -> String {
        switch id {
        case .currentShift: "Aktuelle Schicht"
        case .calendar: "Kalender"
        case .interventionStats: "Einsatzstatistik"
        case .recentInterventions: "Letzte Einsätze"
        case .rosters: "Dienstpläne"
        case .activitySurveys: "Offene Umfragen"
        }
    }

    static func recentInterventionsTitle(hours: Int) -> String {
        "Letzte Einsätze (\(clamp(hours, to: recentInterventionsHoursRange)) Std.)"
    }

    static func defaultWidgets() -> [OverviewDashboardWidget] {
        widgetOrder.map { OverviewDashboardWidget(id: $0, visible: true) }
    }

    /// Unknown ids are dropped, duplicates collapse to the first, missing ids are
    /// appended visible — `parseOverviewDashboardWidgets`.
    static func normalize(_ raw: [RawDashboardWidget]?) -> [OverviewDashboardWidget] {
        guard let raw else { return defaultWidgets() }
        var parsed: [OverviewDashboardWidget] = []
        var seen = Set<OverviewDashboardWidgetId>()
        for item in raw {
            guard let id = item.id.flatMap(OverviewDashboardWidgetId.init(rawValue:)), !seen.contains(id) else {
                continue
            }
            seen.insert(id)
            parsed.append(OverviewDashboardWidget(id: id, visible: item.visible ?? true))
        }
        for id in widgetOrder where !seen.contains(id) {
            parsed.append(OverviewDashboardWidget(id: id, visible: true))
        }
        return parsed
    }

    static func move(
        _ widgets: [OverviewDashboardWidget],
        from fromIndex: Int,
        to toIndex: Int
    ) -> [OverviewDashboardWidget] {
        guard fromIndex != toIndex, fromIndex >= 0, toIndex >= 0,
              fromIndex < widgets.count, toIndex < widgets.count
        else { return widgets }
        var next = widgets
        let item = next.remove(at: fromIndex)
        next.insert(item, at: toIndex)
        return next
    }

    static func setVisible(
        _ widgets: [OverviewDashboardWidget],
        id: OverviewDashboardWidgetId,
        visible: Bool
    ) -> [OverviewDashboardWidget] {
        widgets.map { widget in
            guard widget.id == id else { return widget }
            var copy = widget
            copy.visible = visible
            return copy
        }
    }

    static func visibleWidgets(
        _ widgets: [OverviewDashboardWidget],
        canReadCalendars: Bool,
        canReadAlarms: Bool
    ) -> [OverviewDashboardWidget] {
        widgets.filter { widget in
            guard widget.visible else { return false }
            switch widget.id {
            case .calendar: return canReadCalendars
            case .interventionStats, .recentInterventions: return canReadAlarms
            case .currentShift, .rosters, .activitySurveys: return true
            }
        }
    }

    /// Whether a widget's switch is disabled in the settings — permission-gated widgets.
    static func isGated(_ id: OverviewDashboardWidgetId, canReadCalendars: Bool, canReadAlarms: Bool) -> Bool {
        switch id {
        case .calendar: !canReadCalendars
        case .interventionStats, .recentInterventions: !canReadAlarms
        case .currentShift, .rosters, .activitySurveys: false
        }
    }

    /// `clampDays` etc. in DashboardSettingsScreen: `Math.round(value) || default` — an
    /// unparseable or zero value falls back to the default before clamping.
    static func clamp(_ value: Int?, to range: ClosedRange<Int>, default fallback: Int) -> Int {
        let base = (value ?? 0) == 0 ? fallback : (value ?? fallback)
        return clamp(base, to: range)
    }

    static func clamp(_ value: Int, to range: ClosedRange<Int>) -> Int {
        min(range.upperBound, max(range.lowerBound, value))
    }
}
