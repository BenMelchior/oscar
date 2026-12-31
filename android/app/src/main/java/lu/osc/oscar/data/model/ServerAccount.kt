package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * One signed-in Oscar server. Persisted as JSON by `AccountStore` (hence `data.model`, which the
 * ProGuard keep rule covers); the refresh token lives in `TokenStore` under [id]. Identity is
 * the API URL ([baseUrl]): re-adding a URL re-logs the same entry instead of creating a second
 * one. [webUrl] is the address of the web app, which is what people type and what lists show;
 * the API is found from it (`ServerResolver`) and looked up again there should it move.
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
    /**
     * Normalised origin of the web app. `null` for an account added by API address on a backend
     * that does not report its web app, and for entries stored by older versions until the
     * server is asked again.
     */
    @SerialName("webUrl") val webUrl: String? = null,
) {
    /** `host[:port]` for lists, without the scheme: the web address when known, else the API's. */
    val host: String get() = (webUrl ?: baseUrl).substringAfter("://")
}
