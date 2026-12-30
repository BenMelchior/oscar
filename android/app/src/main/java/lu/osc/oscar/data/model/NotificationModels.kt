package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** `UnitInterventionNotificationSubscription` (services/intervention_notifications.rs). */
@Serializable
data class UnitSubscription(
    @SerialName("unitId") val unitId: String,
    @SerialName("unitName") val unitName: String,
    @SerialName("vehicleName") val vehicleName: String? = null,
    @SerialName("pushEnabled") val pushEnabled: Boolean = false,
    @SerialName("frontendEnabled") val frontendEnabled: Boolean = false,
)

@Serializable
data class InterventionNotificationSettings(
    @SerialName("primaryEntityName") val primaryEntityName: String? = null,
    @SerialName("units") val units: List<UnitSubscription> = emptyList(),
)

@Serializable
data class PatchSubscription(
    @SerialName("unitId") val unitId: String,
    @SerialName("pushEnabled") val pushEnabled: Boolean,
    @SerialName("frontendEnabled") val frontendEnabled: Boolean,
)

@Serializable
data class PatchSubscriptionsRequest(
    @SerialName("subscriptions") val subscriptions: List<PatchSubscription>,
)
