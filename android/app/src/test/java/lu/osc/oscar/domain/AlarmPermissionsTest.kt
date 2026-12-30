package lu.osc.oscar.domain

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * These cases are the contract shared with `frontend/src/lib/alarm-permissions.ts`
 * and `ios/OscarTests/AlarmPermissionsTests.swift`.
 * If a case here changes, the other clients change with it.
 */
class AlarmPermissionsTest {
    @Test
    fun `null permissions deny everything`() {
        assertFalse(AlarmPermissions.canViewAlarms(null))
        assertFalse(AlarmPermissions.canViewAlarmDetails(null))
    }

    @Test
    fun `see_own grants list access`() {
        assertTrue(AlarmPermissions.canViewAlarms(listOf("alarms:see_own")))
    }

    @Test
    fun `see_all grants list access`() {
        assertTrue(AlarmPermissions.canViewAlarms(listOf("alarms:see_all")))
    }

    /** The removed `alarms:read` permission must not grant anything. */
    @Test
    fun `legacy read permission grants nothing`() {
        assertFalse(AlarmPermissions.canViewAlarms(listOf("alarms:read")))
        assertFalse(AlarmPermissions.canViewAlarmDetails(listOf("alarms:read")))
    }

    @Test
    fun `details require view_details`() {
        assertFalse(AlarmPermissions.canViewAlarmDetails(listOf("alarms:see_all")))
        assertTrue(AlarmPermissions.canViewAlarmDetails(listOf("alarms:view_details")))
    }

    @Test
    fun `canOpenIntervention needs view_details or the item flag`() {
        assertFalse(AlarmPermissions.canOpenIntervention(null, null))
        assertFalse(AlarmPermissions.canOpenIntervention(listOf("alarms:see_own"), null))
        assertFalse(AlarmPermissions.canOpenIntervention(listOf("alarms:see_own"), false))
        assertTrue(AlarmPermissions.canOpenIntervention(listOf("alarms:see_own"), true))
        assertTrue(AlarmPermissions.canOpenIntervention(null, true))
        // The permission wins over a "not coming" answer.
        assertTrue(AlarmPermissions.canOpenIntervention(listOf("alarms:view_details"), false))
        assertFalse(AlarmPermissions.canOpenIntervention(listOf("alarms:read"), false))
    }
}
