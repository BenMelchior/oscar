package lu.osc.oscar.domain

import java.net.URI
import java.net.URISyntaxException

/** DAVx5 hand-off for the CalDAV account of `services/caldav_access.rs`. */
object CalDavSetup {
    const val DAVX5_PACKAGE = "at.bitfire.davdroid"
    const val PLAY_STORE_MARKET_URL = "market://details?id=$DAVX5_PACKAGE"
    const val PLAY_STORE_WEB_URL = "https://play.google.com/store/apps/details?id=$DAVX5_PACKAGE"
    const val FDROID_URL = "https://f-droid.org/packages/$DAVX5_PACKAGE/"

    /** Login-intent extras DAVx5 reads alongside the URL. */
    const val EXTRA_USERNAME = "username"
    const val EXTRA_PASSWORD = "password"

    private const val MAX_NAME_CHARS = 100

    /**
     * `caldavs://host[:port]/dav/` — `caldav://` when the server runs without TLS — the URL
     * DAVx5's login screen accepts. `null` when [serverUrl] has no host.
     */
    fun davx5Uri(
        serverUrl: String,
        useSsl: Boolean,
    ): String? {
        val uri =
            try {
                URI(serverUrl.trim())
            } catch (e: URISyntaxException) {
                return null
            }
        val host = uri.host?.takeIf { it.isNotEmpty() } ?: return null
        val scheme = if (useSsl) "caldavs" else "caldav"
        val port = if (uri.port == -1) "" else ":${uri.port}"
        val path = uri.rawPath?.takeIf { it.isNotEmpty() } ?: "/dav/"
        return "$scheme://$host$port$path"
    }

    /** The default device name: the phone model, cut to the backend's 100 characters. */
    fun defaultDeviceName(model: String?): String =
        model
            ?.trim()
            ?.take(MAX_NAME_CHARS)
            ?.ifEmpty { null } ?: "Android"
}
