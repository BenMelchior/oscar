package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import lu.osc.oscar.domain.Formatters

// Activities with attendance surveys (handlers/activities.rs, services/activities.rs) — camelCase.
// Participant state: `present` | `excused` | `absent`; survey state: `not_started` | `open` | `closed`.

object ParticipantState {
    const val PRESENT = "present"
    const val EXCUSED = "excused"
    const val ABSENT = "absent"

    fun label(state: String?): String =
        when (state) {
            PRESENT -> "Anwesend"
            EXCUSED -> "Abgemeldet"
            ABSENT -> "Abwesend"
            else -> "Keine Antwort"
        }
}

object SurveyState {
    const val NOT_STARTED = "not_started"
    const val OPEN = "open"
    const val CLOSED = "closed"
}

/** `GET /api/activities/mine/surveys`. */
@Serializable
data class OpenSurveyItem(
    @SerialName("id") val id: String,
    @SerialName("categoryName") val categoryName: String,
    @SerialName("groupName") val groupName: String,
    @SerialName("description") val description: String? = null,
    @SerialName("startAt") val startAt: String,
    @SerialName("endAt") val endAt: String,
    @SerialName("surveyClosesAt") val surveyClosesAt: String? = null,
    @SerialName("myState") val myState: String? = null,
) {
    val label: String get() = ActivityLabel.of(categoryName, startAt)
}

/** `GET /api/activities/{id}` as a member sees it (`participants` / `counts` are null and not modelled). */
@Serializable
data class ActivityDetail(
    @SerialName("id") val id: String,
    @SerialName("categoryName") val categoryName: String,
    @SerialName("groupName") val groupName: String,
    @SerialName("description") val description: String? = null,
    @SerialName("startAt") val startAt: String,
    @SerialName("endAt") val endAt: String,
    @SerialName("surveyState") val surveyState: String = SurveyState.NOT_STARTED,
    @SerialName("surveyClosesAt") val surveyClosesAt: String? = null,
    @SerialName("closedAt") val closedAt: String? = null,
    @SerialName("isMember") val isMember: Boolean = false,
    @SerialName("myState") val myState: String? = null,
) {
    val label: String get() = ActivityLabel.of(categoryName, startAt)
    val isSurveyOpen: Boolean get() = surveyState == SurveyState.OPEN && closedAt == null
}

/** `POST /api/activities/{id}/survey/respond` response. */
@Serializable
data class ActivityParticipant(
    @SerialName("userId") val userId: String,
    @SerialName("displayName") val displayName: String,
    @SerialName("handle") val handle: String,
    @SerialName("state") val state: String? = null,
    @SerialName("isMember") val isMember: Boolean = false,
    @SerialName("updatedAt") val updatedAt: String? = null,
)

/** `answer` is `present` | `excused`. */
@Serializable
data class SurveyRespondRequest(
    @SerialName("answer") val answer: String,
)

object ActivityLabel {
    /** "Schulung · Mi, 12.11.2026 19:00" — mirrors `activity_label` on the backend. */
    fun of(
        categoryName: String,
        startAt: String,
    ): String = "${categoryName.trim()} · ${Formatters.formatWeekdayDateTime(startAt)}"
}
