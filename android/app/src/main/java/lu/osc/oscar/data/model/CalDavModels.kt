package lu.osc.oscar.data.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** `CalDavAppPassword` (services/caldav_access.rs): one device, never the password itself. */
@Serializable
data class CalDavAppPassword(
    @SerialName("id") val id: String,
    @SerialName("name") val name: String,
    /** First four characters of the password, for recognising a device. */
    @SerialName("prefix") val prefix: String,
    @SerialName("createdAt") val createdAt: String,
    @SerialName("lastUsedAt") val lastUsedAt: String? = null,
)

@Serializable
data class CalDavAccount(
    @SerialName("serverUrl") val serverUrl: String,
    @SerialName("principalUrl") val principalUrl: String,
    @SerialName("username") val username: String,
    @SerialName("useSsl") val useSsl: Boolean,
    /** Active passwords, newest first. */
    @SerialName("appPasswords") val appPasswords: List<CalDavAppPassword> = emptyList(),
)

/** `IssuedCalDavAppPassword`: the backend flattens the [CalDavAppPassword] fields into this object. */
@Serializable
data class IssuedCalDavAppPassword(
    @SerialName("id") val id: String,
    @SerialName("name") val name: String,
    @SerialName("prefix") val prefix: String,
    @SerialName("createdAt") val createdAt: String,
    @SerialName("lastUsedAt") val lastUsedAt: String? = null,
    /** Plaintext, shown exactly once. */
    @SerialName("password") val password: String,
    @SerialName("username") val username: String,
    @SerialName("serverUrl") val serverUrl: String,
    @SerialName("principalUrl") val principalUrl: String,
)

@Serializable
data class IssueCalDavAppPasswordRequest(
    @SerialName("name") val name: String,
)

@Serializable
data class CreateCalDavProfileTicketRequest(
    @SerialName("name") val name: String,
)

/** Single use, valid for 10 minutes. The iOS profile flow; Android only has the call for parity. */
@Serializable
data class CalDavProfileTicket(
    @SerialName("url") val url: String,
    @SerialName("expiresAt") val expiresAt: String,
)
