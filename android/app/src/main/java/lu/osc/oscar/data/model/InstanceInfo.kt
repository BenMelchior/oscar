package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * `GET /api/public/instance` (`InstanceInfoResponse` in handlers/instance.rs): the identity of
 * one Oscar backend. `id` is generated once per database, `name` is the server's
 * `INSTANCE_NAME` ("Oscar" by default) and prefixes every push title. [demo] is present only on
 * a server run as a public demo; production servers omit the key.
 */
@Serializable
data class InstanceInfo(
    @SerialName("id") val id: String,
    /**
     * The web app's origin (`FRONTEND_URL`); absent on backends that predate it. Proves that an
     * API found through a web address belongs to that address (`ServerResolver`).
     */
    @SerialName("webUrl") val webUrl: String? = null,
    @SerialName("name") val name: String,
    @SerialName("privacyUrl") val privacyUrl: String = "",
    @SerialName("imprintUrl") val imprintUrl: String = "",
    @SerialName("demo") val demo: DemoInfo? = null,
)

/**
 * The published demo login (`DemoInfo` in handlers/instance.rs). The code is public by design;
 * it is shown on the login card and never persisted. [resetsAt] is the nightly reset as `HH:MM`.
 */
@Serializable
data class DemoInfo(
    @SerialName("loginEmail") val loginEmail: String,
    @SerialName("loginCode") val loginCode: String,
    @SerialName("resetsAt") val resetsAt: String,
)

/** `POST /api/demo/alarm` → 201 (`handlers/demo.rs`). */
@Serializable
data class DemoAlarmResponse(
    @SerialName("alarmId") val alarmId: String,
    @SerialName("keyword") val keyword: String = "",
)
