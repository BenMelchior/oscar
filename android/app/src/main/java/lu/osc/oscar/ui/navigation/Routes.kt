package lu.osc.oscar.ui.navigation

import kotlinx.serialization.Serializable

// Type-safe destinations. Deep links: oscar://interventions/{alarmId}, oscar://rosters/{unitId},
// oscar://activities/{activityId}. oscar://alarm-response/{alarmId} opens InterventionDetail and
// refreshes the feedback overlay on top (MainActivity), like the `AlarmResponse` push target.

@Serializable
object Main

@Serializable
data class InterventionDetail(
    val alarmId: String,
)

@Serializable
data class RosterDetail(
    val unitId: String,
    val focusOnCurrent: Boolean = true,
    /** ISO `LocalDate` carried over by the roster switcher; optional so the deep link still works. */
    val initialDay: String? = null,
)

@Serializable
data class ActivitySurvey(
    val activityId: String,
)

@Serializable
object Settings

/** Settings → Konten: the signed-in servers. */
@Serializable
object Accounts

@Serializable
object DashboardSettings

@Serializable
object NotificationSettings

@Serializable
object CalDavSettings

@Serializable
object OwnAuditLog

@Serializable
object TabBarSettings

/**
 * The five native pages; [id] is the backend's `MobileTabId`. The bar shows the user's
 * `mobileTabBar` subset; every page stays reachable from the logo menu.
 */
enum class MainTab(
    val id: String,
    val title: String,
) {
    OVERVIEW("overview", "Übersicht"),
    SHIFTS("shifts", "Schichten"),
    ROSTERS("rosters", "Dienstpläne"),
    INTERVENTIONS("interventions", "Einsätze"),
    CALENDAR("calendar", "Kalender"),
    ;

    /** Übersicht and Dienstpläne can be reordered but never leave the bar. */
    val isRequired: Boolean get() = this == OVERVIEW || this == ROSTERS

    companion object {
        const val MAX_BAR_COUNT = 5

        val defaultIds: List<String> = entries.map { it.id }

        /**
         * Stored `mobileTabBar` → bar. Unknown ids (from a newer server) are dropped; a bar
         * without both required tabs reads as the default.
         */
        fun barFromIds(ids: List<String>): List<MainTab> {
            val tabs = ids.mapNotNull { id -> entries.firstOrNull { it.id == id } }.distinct()
            val valid = OVERVIEW in tabs && ROSTERS in tabs && tabs.size <= MAX_BAR_COUNT
            return if (valid) tabs else entries.toList()
        }
    }
}
