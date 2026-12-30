package lu.osc.oscar.domain

import lu.osc.oscar.data.model.OverviewDashboardWidget
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OverviewDashboardTest {
    @Test
    fun `parse drops unknown ids, collapses duplicates and appends missing widgets visible`() {
        val parsed =
            OverviewDashboard.parse(
                listOf(
                    OverviewDashboardWidget("rosters", false),
                    OverviewDashboardWidget("bogus", true),
                    OverviewDashboardWidget("rosters", true),
                    OverviewDashboardWidget("calendar", true),
                ),
            )
        assertEquals(
            listOf(
                "rosters",
                "calendar",
                "current_shift",
                "intervention_stats",
                "recent_interventions",
                "activity_surveys",
            ),
            parsed.map {
                it.id
            },
        )
        assertFalse(parsed[0].visible)
        assertTrue(parsed.drop(1).all { it.visible })
    }

    @Test
    fun `parse of null yields the default order`() {
        assertEquals(OverviewDashboard.WIDGET_IDS, OverviewDashboard.parse(null).map { it.id })
    }

    @Test
    fun `move reorders and rejects out of range indices`() {
        val widgets = OverviewDashboard.defaultWidgets()
        val moved = OverviewDashboard.move(widgets, 0, 2)
        assertEquals(
            listOf(
                "calendar",
                "intervention_stats",
                "current_shift",
                "recent_interventions",
                "rosters",
                "activity_surveys",
            ),
            moved.map {
                it.id
            },
        )
        assertEquals(widgets, OverviewDashboard.move(widgets, 0, 9))
        assertEquals(widgets, OverviewDashboard.move(widgets, 3, 3))
    }

    @Test
    fun `visibleWidgets gates calendar and alarm widgets on permissions`() {
        val widgets = OverviewDashboard.setVisible(OverviewDashboard.defaultWidgets(), "rosters", false)
        val visible = OverviewDashboard.visibleWidgets(widgets, canReadCalendars = false, canReadAlarms = false)
        assertEquals(listOf("current_shift", "activity_surveys"), visible.map { it.id })
        val all = OverviewDashboard.visibleWidgets(widgets, canReadCalendars = true, canReadAlarms = true)
        assertEquals(
            listOf("current_shift", "calendar", "intervention_stats", "recent_interventions", "activity_surveys"),
            all.map { it.id },
        )
    }

    @Test
    fun `activity_surveys is a known widget id with a label`() {
        val parsed = OverviewDashboard.parse(listOf(OverviewDashboardWidget("activity_surveys", false)))
        assertEquals("activity_surveys", parsed.first().id)
        assertFalse(parsed.first().visible)
        assertEquals("Offene Umfragen", OverviewDashboard.WIDGET_LABELS["activity_surveys"])
    }

    @Test
    fun `recent interventions title clamps the hours`() {
        assertEquals("Letzte Einsätze (2 Std.)", OverviewDashboard.recentInterventionsTitle(2))
        assertEquals("Letzte Einsätze (48 Std.)", OverviewDashboard.recentInterventionsTitle(99))
        assertEquals("Letzte Einsätze (1 Std.)", OverviewDashboard.recentInterventionsTitle(0))
    }
}
