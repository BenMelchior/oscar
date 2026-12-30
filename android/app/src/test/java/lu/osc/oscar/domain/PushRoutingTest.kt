package lu.osc.oscar.domain

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PushRoutingTest {
    @Test
    fun `InterventionDetail with alarmId opens the detail`() {
        assertEquals(
            PushTarget.InterventionDetail(ALARM_ID),
            PushRouting.target(
                mapOf(
                    "targetScreen" to "InterventionDetail",
                    "alarmId" to ALARM_ID,
                    "type" to "intervention_created",
                ),
            ),
        )
    }

    @Test
    fun `InterventionDetail without alarmId just opens the app`() {
        assertEquals(
            PushTarget.None,
            PushRouting.target(mapOf("targetScreen" to "InterventionDetail", "alarmId" to "")),
        )
        assertEquals(PushTarget.None, PushRouting.target(mapOf("targetScreen" to "InterventionDetail")))
    }

    @Test
    fun `Interventions selects the tab, anything else is None`() {
        assertEquals(PushTarget.Interventions, PushRouting.target(mapOf("targetScreen" to "Interventions")))
        assertEquals(PushTarget.None, PushRouting.target(mapOf("targetScreen" to "InternshipRequests")))
        assertEquals(PushTarget.None, PushRouting.target(emptyMap()))
    }

    @Test
    fun `ActivitySurvey with a UUID activityId opens the survey, otherwise None`() {
        assertEquals(
            PushTarget.ActivitySurvey(ALARM_ID),
            PushRouting.target(
                mapOf(
                    "targetScreen" to "ActivitySurvey",
                    "activityId" to ALARM_ID,
                    "type" to "activity_survey_opened",
                ),
            ),
        )
        assertEquals(PushTarget.None, PushRouting.target(mapOf("targetScreen" to "ActivitySurvey")))
        assertEquals(
            PushTarget.None,
            PushRouting.target(mapOf("targetScreen" to "ActivitySurvey", "activityId" to "../auth/me")),
        )
    }

    @Test
    fun `AlarmResponse with a UUID alarmId opens the detail under the overlay, otherwise None`() {
        // MainActivity opens the detail for this target and reloads the open rounds on top.
        assertEquals(
            PushTarget.AlarmResponse(ALARM_ID),
            PushRouting.target(
                mapOf(
                    "targetScreen" to "AlarmResponse",
                    "alarmId" to ALARM_ID,
                    "incidentNumber" to "2026-TEST-0001",
                    "type" to "alarm_backup_requested",
                ),
            ),
        )
        assertEquals(PushTarget.None, PushRouting.target(mapOf("targetScreen" to "AlarmResponse")))
        assertEquals(
            PushTarget.None,
            PushRouting.target(mapOf("targetScreen" to "AlarmResponse", "alarmId" to "../auth/me")),
        )
    }

    @Test
    fun `AlarmResponse target keeps its mapping and InterventionDetail still opens the detail`() {
        val data = mapOf("targetScreen" to "AlarmResponse", "alarmId" to ALARM_ID)
        val target = PushRouting.target(data)
        assertEquals(PushTarget.AlarmResponse(ALARM_ID), target)
        // Both targets open the detail; only AlarmResponse also refreshes the overlay.
        assertEquals(
            PushTarget.InterventionDetail(ALARM_ID),
            PushRouting.target(data + ("targetScreen" to "InterventionDetail")),
        )
    }

    @Test
    fun `non-UUID alarm ids are not routed`() {
        for (id in listOf("abc", "..", "../auth/me", "$ALARM_ID/x")) {
            assertEquals(
                PushTarget.None,
                PushRouting.target(mapOf("targetScreen" to "InterventionDetail", "alarmId" to id)),
            )
        }
    }

    @Test
    fun `instanceId is parsed when it is a UUID`() {
        assertEquals(
            INSTANCE_ID,
            PushRouting.instanceId(
                mapOf("instanceId" to INSTANCE_ID, "instanceName" to "Feuerwehr B", "targetScreen" to "Interventions"),
            ),
        )
        assertEquals(INSTANCE_ID.uppercase(), PushRouting.instanceId(mapOf("instanceId" to INSTANCE_ID.uppercase())))
    }

    @Test
    fun `missing or malformed instanceId is null, so the push is dropped`() {
        // An old backend sends no instanceId at all.
        assertNull(PushRouting.instanceId(mapOf("targetScreen" to "Interventions")))
        assertNull(PushRouting.instanceId(mapOf("instanceId" to null)))
        for (value in listOf("", "abc", "../auth/me", "$INSTANCE_ID/x")) {
            assertNull(PushRouting.instanceId(mapOf("instanceId" to value)))
        }
    }

    private companion object {
        const val ALARM_ID = "3f2b8c1e-9a4d-4e7b-8c2a-1d5e6f7a8b9c"
        const val INSTANCE_ID = "4f0c1b2a-7d3e-4c5f-9a1b-2c3d4e5f6a7b"
    }
}
