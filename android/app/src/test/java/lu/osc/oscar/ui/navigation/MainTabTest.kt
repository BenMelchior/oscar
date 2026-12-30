package lu.osc.oscar.ui.navigation

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MainTabTest {
    private val defaultBar = MainTab.entries.toList()

    @Test
    fun `barFromIds keeps the stored order`() {
        assertEquals(
            listOf(MainTab.ROSTERS, MainTab.CALENDAR, MainTab.OVERVIEW),
            MainTab.barFromIds(listOf("rosters", "calendar", "overview")),
        )
    }

    @Test
    fun `barFromIds drops unknown and duplicate ids`() {
        assertEquals(
            listOf(MainTab.OVERVIEW, MainTab.ROSTERS),
            MainTab.barFromIds(listOf("overview", "map", "rosters", "overview")),
        )
    }

    @Test
    fun `barFromIds falls back when a required tab is missing`() {
        assertEquals(defaultBar, MainTab.barFromIds(listOf("overview", "calendar")))
        assertEquals(defaultBar, MainTab.barFromIds(listOf("news", "rosters")))
        assertEquals(defaultBar, MainTab.barFromIds(emptyList()))
    }

    @Test
    fun `default ids are all five tabs`() {
        assertEquals(listOf("overview", "shifts", "rosters", "interventions", "calendar"), MainTab.defaultIds)
        assertEquals(defaultBar, MainTab.barFromIds(MainTab.defaultIds))
    }

    @Test
    fun `an off-bar page returns to the last bar tab on back`() {
        val router = AppRouter()
        router.setBarTabs(listOf(MainTab.ROSTERS, MainTab.OVERVIEW))
        router.selectTab(MainTab.ROSTERS)
        router.selectTab(MainTab.INTERVENTIONS)
        assertEquals(MainTab.INTERVENTIONS, router.selectedTab.value)
        assertTrue(router.backToBar())
        assertEquals(MainTab.ROSTERS, router.selectedTab.value)
        assertFalse(router.backToBar())
    }

    @Test
    fun `a selected tab that leaves the bar selects the first one`() {
        val router = AppRouter()
        router.selectTab(MainTab.CALENDAR)
        router.setBarTabs(listOf(MainTab.OVERVIEW, MainTab.ROSTERS))
        assertEquals(MainTab.OVERVIEW, router.selectedTab.value)
    }
}
