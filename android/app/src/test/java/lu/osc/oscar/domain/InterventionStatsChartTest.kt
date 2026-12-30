package lu.osc.oscar.domain

import lu.osc.oscar.data.model.InterventionStatsByUnitItem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class InterventionStatsChartTest {
    private fun unit(
        id: String,
        count: Int,
        entity: String? = null,
    ) = InterventionStatsByUnitItem(id, "Unit $id", entity, count)

    @Test
    fun `slices skip zero counts and sweep the full circle`() {
        val slices = InterventionStatsChart.buildSlices(listOf(unit("a", 3), unit("b", 0), unit("c", 1)))
        assertEquals(listOf("a", "c"), slices.map { it.id })
        assertEquals(0.0, slices[0].startAngle, 1e-9)
        assertEquals(270.0, slices[0].endAngle, 1e-9)
        assertEquals(360.0, slices[1].endAngle, 1e-9)
        assertEquals(75.0, slices[0].percentage, 1e-9)
        assertEquals(InterventionStatsChart.PIE_COLORS[0], slices[0].color)
        assertEquals(InterventionStatsChart.PIE_COLORS[1], slices[1].color)
    }

    @Test
    fun `no interventions means no slices`() {
        assertTrue(InterventionStatsChart.buildSlices(listOf(unit("a", 0))).isEmpty())
    }

    @Test
    fun `percentages format in German with one fraction digit below ten`() {
        assertEquals("75", InterventionStatsChart.formatPiePercentage(75.0))
        assertEquals("33,3", InterventionStatsChart.formatPiePercentage(33.333))
        assertEquals("5,0", InterventionStatsChart.formatPiePercentage(5.0))
        assertEquals("7,5", InterventionStatsChart.formatPiePercentage(7.5))
    }

    @Test
    fun `entity filter only applies with view_all and a non-empty list`() {
        val units = listOf(unit("a", 1, "CIS A"), unit("b", 1, "CIS B"), unit("c", 1, null))
        assertEquals(
            units,
            InterventionStatsChart.filterUnitsByEntity(units, canViewAll = false, entityNames = listOf("CIS A")),
        )
        assertEquals(
            units,
            InterventionStatsChart.filterUnitsByEntity(units, canViewAll = true, entityNames = emptyList()),
        )
        assertEquals(
            listOf(
                "a",
            ),
            InterventionStatsChart
                .filterUnitsByEntity(
                    units,
                    canViewAll = true,
                    entityNames = listOf("CIS A"),
                ).map {
                    it.unitId
                },
        )
    }
}
