package lu.osc.oscar.domain

import lu.osc.oscar.data.model.OverviewDashboardWidget

/** Port of `mobile/src/lib/overview-dashboard.ts`. */
object OverviewDashboard {
    const val CURRENT_SHIFT = "current_shift"
    const val CALENDAR = "calendar"
    const val INTERVENTION_STATS = "intervention_stats"
    const val RECENT_INTERVENTIONS = "recent_interventions"
    const val ROSTERS = "rosters"
    const val ACTIVITY_SURVEYS = "activity_surveys"

    val WIDGET_IDS: List<String> =
        listOf(CURRENT_SHIFT, CALENDAR, INTERVENTION_STATS, RECENT_INTERVENTIONS, ROSTERS, ACTIVITY_SURVEYS)

    val WIDGET_LABELS: Map<String, String> =
        mapOf(
            CURRENT_SHIFT to "Aktuelle Schicht",
            CALENDAR to "Kalender",
            INTERVENTION_STATS to "Einsatzstatistik",
            RECENT_INTERVENTIONS to "Letzte Einsätze",
            ROSTERS to "Dienstpläne",
            ACTIVITY_SURVEYS to "Offene Umfragen",
        )

    const val DEFAULT_RECENT_INTERVENTIONS_HOURS = 2
    const val RECENT_INTERVENTIONS_HOURS_MIN = 1
    const val RECENT_INTERVENTIONS_HOURS_MAX = 48

    fun recentInterventionsTitle(hours: Int): String {
        val clamped = hours.coerceIn(RECENT_INTERVENTIONS_HOURS_MIN, RECENT_INTERVENTIONS_HOURS_MAX)
        return "Letzte Einsätze ($clamped Std.)"
    }

    fun defaultWidgets(): List<OverviewDashboardWidget> = WIDGET_IDS.map { OverviewDashboardWidget(it, true) }

    /** Unknown ids are dropped, duplicates collapse to the first, missing ids are appended visible. */
    fun parse(raw: List<OverviewDashboardWidget>?): List<OverviewDashboardWidget> {
        if (raw == null) return defaultWidgets()
        val parsed = mutableListOf<OverviewDashboardWidget>()
        val seen = mutableSetOf<String>()
        for (item in raw) {
            if (item.id !in WIDGET_IDS || item.id in seen) continue
            seen += item.id
            parsed += OverviewDashboardWidget(item.id, item.visible)
        }
        for (id in WIDGET_IDS) {
            if (id !in seen) parsed += OverviewDashboardWidget(id, true)
        }
        return parsed
    }

    fun move(
        widgets: List<OverviewDashboardWidget>,
        fromIndex: Int,
        toIndex: Int,
    ): List<OverviewDashboardWidget> {
        if (fromIndex == toIndex || fromIndex < 0 || toIndex < 0) return widgets
        if (fromIndex >= widgets.size || toIndex >= widgets.size) return widgets
        val next = widgets.toMutableList()
        val item = next.removeAt(fromIndex)
        next.add(toIndex, item)
        return next
    }

    fun setVisible(
        widgets: List<OverviewDashboardWidget>,
        id: String,
        visible: Boolean,
    ): List<OverviewDashboardWidget> = widgets.map { if (it.id == id) it.copy(visible = visible) else it }

    fun visibleWidgets(
        widgets: List<OverviewDashboardWidget>,
        canReadCalendars: Boolean,
        canReadAlarms: Boolean,
    ): List<OverviewDashboardWidget> =
        widgets.filter { w ->
            when {
                !w.visible -> false
                w.id == CALENDAR && !canReadCalendars -> false
                w.id == INTERVENTION_STATS && !canReadAlarms -> false
                w.id == RECENT_INTERVENTIONS && !canReadAlarms -> false
                else -> true
            }
        }

    /** Which toggles are disabled in Dashboard settings. */
    fun isWidgetDisabled(
        id: String,
        canReadCalendars: Boolean,
        canReadAlarms: Boolean,
    ): Boolean =
        (id == CALENDAR && !canReadCalendars) ||
            ((id == INTERVENTION_STATS || id == RECENT_INTERVENTIONS) && !canReadAlarms)
}
