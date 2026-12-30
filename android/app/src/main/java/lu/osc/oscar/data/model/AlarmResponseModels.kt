package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// Alarm responses (handlers/alarms.rs, services/alarm_responses.rs) — camelCase, RFC 3339 timestamps.
// Answer: `coming` | `coming_later` | `not_coming`; respondent role: `on_duty` | `backup`.

object AlarmResponseAnswer {
    const val COMING = "coming"
    const val COMING_LATER = "coming_later"
    const val NOT_COMING = "not_coming"

    /** Button order everywhere: coming, coming later, not coming. */
    val ALL: List<String> = listOf(COMING, COMING_LATER, NOT_COMING)

    fun label(answer: String?): String =
        when (answer) {
            COMING -> "Ich komme"
            COMING_LATER -> "Komme später (>20 Min.)"
            NOT_COMING -> "Ich komme nicht"
            else -> "Keine Antwort"
        }

    /** The short labels of the three big buttons (overlay and dashboard box). */
    fun buttonLabel(answer: String): String =
        when (answer) {
            COMING -> "Komme"
            COMING_LATER -> "Komme später"
            else -> "Komme nicht"
        }

    /** Answers that open the intervention page without `alarms:view_details`. */
    fun grantsDetailAccess(answer: String?): Boolean = answer == COMING || answer == COMING_LATER
}

object RespondentRole {
    const val ON_DUTY = "on_duty"
    const val BACKUP = "backup"

    fun label(role: String): String =
        when (role) {
            ON_DUTY -> "Schicht"
            else -> "Alarmgruppe"
        }
}

/** The alarm as the response endpoints describe it. */
@Serializable
data class AlarmResponseAlarm(
    @SerialName("alarmId") val alarmId: String,
    @SerialName("incidentNumber") val incidentNumber: String,
    @SerialName("keyword") val keyword: String? = null,
    @SerialName("resourceCalled") val resourceCalled: String? = null,
    @SerialName("unitName") val unitName: String? = null,
    @SerialName("shiftStatus") val shiftStatus: String? = null,
    @SerialName("alarmDatetime") val alarmDatetime: String? = null,
    @SerialName("respondUntil") val respondUntil: String,
    @SerialName("backupRequestedAt") val backupRequestedAt: String? = null,
)

/** `GET` / `PUT /api/alarms/{id}/responses/me` — the caller's own view. */
@Serializable
data class AlarmResponseContext(
    @SerialName("alarm") val alarm: AlarmResponseAlarm,
    @SerialName("role") val role: String,
    @SerialName("isOpen") val isOpen: Boolean,
    @SerialName("myAnswer") val myAnswer: String? = null,
    @SerialName("respondedAt") val respondedAt: String? = null,
)

/** One entry of the `coming` / `comingLater` / `notComing` lists; on-duty crew carries no `respondedAt`. */
@Serializable
data class AlarmResponder(
    @SerialName("userId") val userId: String,
    @SerialName("displayName") val displayName: String,
    @SerialName("handle") val handle: String,
    @SerialName("role") val role: String,
    @SerialName("respondedAt") val respondedAt: String? = null,
)

/** `coming` includes the on-duty crew; `noAnswer` = backup members without a row. */
@Serializable
data class AlarmResponseCounts(
    @SerialName("coming") val coming: Int = 0,
    @SerialName("comingLater") val comingLater: Int = 0,
    @SerialName("notComing") val notComing: Int = 0,
    @SerialName("noAnswer") val noAnswer: Int = 0,
    @SerialName("eligible") val eligible: Int = 0,
)

/**
 * `GET /api/alarms/{id}/responses` — `alarms:view_details`, or a "coming" / "coming later"
 * answer in the current round. `hasRound` / `notComing` are newer keys; an older backend
 * omits them.
 */
@Serializable
data class AlarmResponsesSummary(
    @SerialName("alarmId") val alarmId: String,
    @SerialName("respondUntil") val respondUntil: String,
    @SerialName("isOpen") val isOpen: Boolean,
    @SerialName("backupRequestedAt") val backupRequestedAt: String? = null,
    @SerialName("backupGroupName") val backupGroupName: String? = null,
    @SerialName("coming") val coming: List<AlarmResponder> = emptyList(),
    @SerialName("comingLater") val comingLater: List<AlarmResponder> = emptyList(),
    @SerialName("notComing") val notComing: List<AlarmResponder> = emptyList(),
    @SerialName("hasRound") val hasRound: Boolean = false,
    @SerialName("counts") val counts: AlarmResponseCounts,
)

/**
 * One item of `GET /api/alarms/pending-responses`: the alarm fields flattened plus the caller's
 * role, own answer and the round's counts. `myAnswer` is only ever set with `includeAnswered=true`;
 * an older backend omits the three newer keys.
 */
@Serializable
data class PendingAlarmResponse(
    @SerialName("alarmId") val alarmId: String,
    @SerialName("incidentNumber") val incidentNumber: String,
    @SerialName("keyword") val keyword: String? = null,
    @SerialName("resourceCalled") val resourceCalled: String? = null,
    @SerialName("unitName") val unitName: String? = null,
    @SerialName("shiftStatus") val shiftStatus: String? = null,
    @SerialName("alarmDatetime") val alarmDatetime: String? = null,
    @SerialName("respondUntil") val respondUntil: String,
    @SerialName("backupRequestedAt") val backupRequestedAt: String? = null,
    @SerialName("role") val role: String,
    @SerialName("myAnswer") val myAnswer: String? = null,
    @SerialName("respondedAt") val respondedAt: String? = null,
    @SerialName("counts") val counts: AlarmResponseCounts? = null,
)

@Serializable
data class PendingAlarmResponsesResponse(
    @SerialName("items") val items: List<PendingAlarmResponse> = emptyList(),
)

/** `answer` is `coming` | `coming_later` | `not_coming`. */
@Serializable
data class AlarmResponseSubmitRequest(
    @SerialName("answer") val answer: String,
)
