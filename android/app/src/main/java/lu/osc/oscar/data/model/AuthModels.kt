package lu.osc.oscar.data.model

import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import lu.osc.oscar.ui.navigation.MainTab

// The backend is the contract; there is no OpenAPI spec and no generated client.
// Casing is MIXED on the wire: most responses use serde `rename_all = "camelCase"`,
// `UserResponse.is_active` and the roster island (RosterModels.kt) are snake_case.
// Every field therefore carries an explicit @SerialName instead of a global strategy.

@Serializable
data class AuthResponse(
    @SerialName("token") val token: String,
    @SerialName("refreshToken") val refreshToken: String,
    @SerialName("user") val user: User,
)

/** One entry of `overviewDashboardWidgets`; unknown ids are dropped by `OverviewDashboard.parse`. */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
data class OverviewDashboardWidget(
    @SerialName("id") val id: String,
    // Required by PatchUserPreferencesRequest: without ALWAYS the default `true` would be
    // dropped on encode (encodeDefaults = false) and the PATCH rejected with 422.
    @EncodeDefault(EncodeDefault.Mode.ALWAYS)
    @SerialName("visible") val visible: Boolean = true,
)

/** `UserResponse` in handlers/auth.rs. `activeMemberInternship` is intentionally ignored. */
@Serializable
data class User(
    @SerialName("id") val id: String,
    @SerialName("name") val name: String = "",
    @SerialName("email") val email: String? = null,
    @SerialName("handle") val handle: String = "",
    @SerialName("is_active") val isActive: Boolean = false,
    @SerialName("roles") val roles: List<String> = emptyList(),
    @SerialName("permissions") val permissions: List<String> = emptyList(),
    @SerialName("entityNames") val entityNames: List<String> = emptyList(),
    @SerialName("hasAvatar") val hasAvatar: Boolean = false,
    @SerialName("overviewCalendarWindowMode") val overviewCalendarWindowMode: String = "days",
    @SerialName("overviewCalendarWindowDays") val overviewCalendarWindowDays: Int = 7,
    @SerialName("overviewCalendarWindowEvents") val overviewCalendarWindowEvents: Int = 20,
    @SerialName("overviewDashboardWidgets") val overviewDashboardWidgets: List<OverviewDashboardWidget> = emptyList(),
    @SerialName("recentInterventionsHours") val recentInterventionsHours: Int = 2,
    @SerialName("overviewRostersExpanded") val overviewRostersExpanded: Boolean = false,
    /** Raw backend ids; map with `MainTab.barFromIds`, which drops ids this version doesn't know. */
    @SerialName("mobileTabBar") val mobileTabBar: List<String> = MainTab.defaultIds,
)

/** `PATCH /api/auth/me/preferences` — every field optional; nulls are omitted on the wire. */
@Serializable
data class PatchUserPreferencesRequest(
    @SerialName("overviewCalendarWindowMode") val overviewCalendarWindowMode: String? = null,
    @SerialName("overviewCalendarWindowDays") val overviewCalendarWindowDays: Int? = null,
    @SerialName("overviewCalendarWindowEvents") val overviewCalendarWindowEvents: Int? = null,
    @SerialName("overviewDashboardWidgets") val overviewDashboardWidgets: List<OverviewDashboardWidget>? = null,
    @SerialName("recentInterventionsHours") val recentInterventionsHours: Int? = null,
    @SerialName("overviewRostersExpanded") val overviewRostersExpanded: Boolean? = null,
    @SerialName("mobileTabBar") val mobileTabBar: List<String>? = null,
)

@Serializable
data class UpdateEmailRequest(
    @SerialName("email") val email: String,
)

/** `PATCH /api/auth/me` — the backend revokes every session after an email change. */
@Serializable
data class UpdateEmailResponse(
    @SerialName("user") val user: User,
    @SerialName("sessionRevoked") val sessionRevoked: Boolean = false,
    @SerialName("message") val message: String? = null,
)

@Serializable
data class LoginRequest(
    @SerialName("email") val email: String,
)

@Serializable
data class VerifyCodeRequest(
    @SerialName("email") val email: String,
    @SerialName("code") val code: String,
)

@Serializable
data class VerifyTokenRequest(
    @SerialName("token") val token: String,
)

@Serializable
data class RefreshRequest(
    @SerialName("refreshToken") val refreshToken: String,
)

/** One entry of the member's own audit trail (`GET /api/auth/me/audit-log`); no `details`. */
@Serializable
data class OwnAuditLogEntry(
    @SerialName("id") val id: String,
    @SerialName("action") val action: String,
    @SerialName("resourceType") val resourceType: String? = null,
    @SerialName("ipAddress") val ipAddress: String? = null,
    @SerialName("createdAt") val createdAt: String,
)

@Serializable
data class OwnAuditLogPage(
    @SerialName("items") val items: List<OwnAuditLogEntry>,
    @SerialName("total") val total: Int,
)
