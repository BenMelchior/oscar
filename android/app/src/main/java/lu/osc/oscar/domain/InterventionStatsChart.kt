package lu.osc.oscar.domain

import lu.osc.oscar.data.model.InterventionStatsByUnitItem
import java.text.DecimalFormat
import java.text.DecimalFormatSymbols

data class InterventionPieSlice(
    val id: String,
    val label: String,
    val sublabel: String?,
    val value: Int,
    val percentage: Double,
    val color: String,
    val startAngle: Double,
    val endAngle: Double,
)

/** Port of `mobile/src/lib/intervention-stats-chart.ts` plus the by-unit sheet helpers. */
object InterventionStatsChart {
    val PIE_COLORS: List<String> =
        listOf(
            "#3b82f6",
            "#22c55e",
            "#f59e0b",
            "#ef4444",
            "#8b5cf6",
            "#06b6d4",
            "#ec4899",
            "#84cc16",
            "#f97316",
            "#6366f1",
            "#14b8a6",
            "#a855f7",
            "#eab308",
            "#64748b",
        )

    val PERIOD_LABELS: Map<String, String> =
        mapOf(
            "today" to "Heute",
            "week" to "Diese Woche",
            "month" to "Dieser Monat",
        )

    fun buildSlices(units: List<InterventionStatsByUnitItem>): List<InterventionPieSlice> {
        val active = units.filter { it.count > 0 }
        val total = active.sumOf { it.count }
        if (total == 0) return emptyList()
        var cursor = 0.0
        return active.mapIndexed { index, unit ->
            val sweep = unit.count.toDouble() / total * 360.0
            val slice =
                InterventionPieSlice(
                    id = unit.unitId,
                    label = unit.unitName,
                    sublabel = unit.entityName,
                    value = unit.count,
                    percentage = unit.count.toDouble() / total * 100.0,
                    color = PIE_COLORS[index % PIE_COLORS.size],
                    startAngle = cursor,
                    endAngle = cursor + sweep,
                )
            cursor += sweep
            slice
        }
    }

    /** de-DE: at least one fraction digit below 10 %, at most one above. */
    fun formatPiePercentage(value: Double): String {
        val symbols = DecimalFormatSymbols(Formatters.locale)
        val pattern = if (value >= 10) "#,##0.#" else "#,##0.0"
        return DecimalFormat(pattern, symbols).format(value)
    }

    /** With `rosters:view_all` and a non-empty entity list, only own entities are shown. */
    fun filterUnitsByEntity(
        units: List<InterventionStatsByUnitItem>,
        canViewAll: Boolean,
        entityNames: List<String>,
    ): List<InterventionStatsByUnitItem> {
        if (!canViewAll || entityNames.isEmpty()) return units
        return units.filter { it.entityName != null && it.entityName in entityNames }
    }
}
