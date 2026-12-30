package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * One signed-in Oscar server. Persisted as JSON by `AccountStore` (hence `data.model`, which the
 * ProGuard keep rule covers); the refresh token lives in `TokenStore` under [id]. Identity is
 * the server URL: re-adding a URL re-logs the same entry instead of creating a second one.
 */
@Serializable
data class ServerAccount(
    @SerialName("id") val id: String,
    /** Normalised origin (`ServerUrl.normalize`): scheme, host and port only. */
    @SerialName("baseUrl") val baseUrl: String,
    @SerialName("instanceId") val instanceId: String,
    @SerialName("instanceName") val instanceName: String,
    /** The backend's user id; decides whether a re-login of this URL is the same person. */
    @SerialName("userId") val userId: String = "",
    @SerialName("email") val email: String,
    @SerialName("userName") val userName: String,
    /** The server rejected the refresh token; the entry stays until the user signs in again. */
    @SerialName("needsReauth") val needsReauth: Boolean = false,
) {
    /** `host[:port]` for lists, without the scheme. */
    val host: String get() = baseUrl.substringAfter("://")
}
