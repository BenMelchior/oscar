package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** `RegisterPushTokenPayload` — `platform` is always `android` here; the token is the FCM token. */
@Serializable
data class RegisterPushTokenRequest(
    @SerialName("token") val token: String,
    @SerialName("platform") val platform: String,
    @SerialName("appVersion") val appVersion: String,
    @SerialName("deviceName") val deviceName: String? = null,
)

@Serializable
data class MessageResponse(
    @SerialName("message") val message: String? = null,
)

/** `POST /api/auth/me/push-token/test`. */
@Serializable
data class TestPushResult(
    @SerialName("deviceCount") val deviceCount: Int = 0,
    @SerialName("sentCount") val sentCount: Int = 0,
)

/** Body of `DELETE /api/auth/me/push-token`. */
@Serializable
data class UnregisterPushTokenRequest(
    @SerialName("token") val token: String,
)
