package lu.osc.oscar.ui.alarmresponse

import lu.osc.oscar.data.model.AlarmResponseAnswer
import lu.osc.oscar.ui.navigation.MainTab
import lu.osc.oscar.ui.navigation.PendingNavigation
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Where the overlay leads after an answer; mirrors `AlarmResponseOverlayTests` on iOS. */
class AlarmResponseOverlayNavigationTest {
    @Test
    fun `coming and coming later open the intervention`() {
        for (answer in listOf(AlarmResponseAnswer.COMING, AlarmResponseAnswer.COMING_LATER)) {
            assertEquals(
                PendingNavigation.OpenIntervention(ALARM_ID),
                AlarmResponseOverlayViewModel.navigationAfter(answer, ALARM_ID, emptyList()),
            )
        }
    }

    @Test
    fun `not coming stays with view_details`() {
        assertNull(
            AlarmResponseOverlayViewModel.navigationAfter(
                AlarmResponseAnswer.NOT_COMING,
                ALARM_ID,
                listOf("alarms:see_own", "alarms:view_details"),
            ),
        )
    }

    @Test
    fun `not coming without view_details goes to the dashboard`() {
        for (permissions in listOf(listOf("alarms:see_own"), emptyList(), null)) {
            assertEquals(
                PendingNavigation.SelectTab(MainTab.OVERVIEW),
                AlarmResponseOverlayViewModel.navigationAfter(AlarmResponseAnswer.NOT_COMING, ALARM_ID, permissions),
            )
        }
    }

    private companion object {
        const val ALARM_ID = "3f2b8c1e-9a4d-4e7b-8c2a-1d5e6f7a8b9c"
    }
}
