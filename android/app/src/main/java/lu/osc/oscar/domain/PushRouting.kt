package lu.osc.oscar.domain

/** Where a notification tap goes; the apps route on `targetScreen` (SPEC.md "Push payloads"). */
sealed interface PushTarget {
    data class InterventionDetail(
        val alarmId: String,
    ) : PushTarget

    data object Interventions : PushTarget

    data class ActivitySurvey(
        val activityId: String,
    ) : PushTarget

    /**
     * `type=alarm_backup_requested`: a feedback round started. The app opens the intervention's
     * detail and reloads the open rounds, so the full-screen overlay asks for the answer on top.
     */
    data class AlarmResponse(
        val alarmId: String,
    ) : PushTarget

    /** Anything else: just open the app. */
    data object None : PushTarget
}

object PushRouting {
    const val KEY_TARGET_SCREEN = "targetScreen"
    const val KEY_ALARM_ID = "alarmId"
    const val KEY_ACTIVITY_ID = "activityId"

    /** The sending server's instance id (`GET /api/public/instance`), on every push since multi-server. */
    const val KEY_INSTANCE_ID = "instanceId"

    /** Alarm ids are UUIDs; intent extras come from any app, so nothing else is routed. */
    private val UUID = Regex("^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")

    fun target(data: Map<String, String?>): PushTarget {
        val screen = data[KEY_TARGET_SCREEN]
        val alarmId = data[KEY_ALARM_ID]?.takeIf { UUID.matches(it) }
        val activityId = data[KEY_ACTIVITY_ID]?.takeIf { UUID.matches(it) }
        return when {
            screen == "InterventionDetail" && alarmId != null -> PushTarget.InterventionDetail(alarmId)
            screen == "Interventions" -> PushTarget.Interventions
            screen == "ActivitySurvey" && activityId != null -> PushTarget.ActivitySurvey(activityId)
            screen == "AlarmResponse" && alarmId != null -> PushTarget.AlarmResponse(alarmId)
            else -> PushTarget.None
        }
    }

    /** The push's `instanceId` when it is a UUID; `null` for an old backend or a malformed value. */
    fun instanceId(data: Map<String, String?>): String? = data[KEY_INSTANCE_ID]?.takeIf { UUID.matches(it) }
}
