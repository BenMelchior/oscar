package lu.osc.oscar.data

import lu.osc.oscar.BuildConfig
import java.net.URI
import java.net.URISyntaxException

/**
 * The server-step input, reduced to an origin. Same rule as `ServerURL.normalize` on iOS:
 * https only (debug builds also allow http to the loopback aliases), scheme + host + port and
 * nothing else — no path, query, fragment, credentials or trailing slash. The host is lowercased
 * and a default port dropped, so one server has exactly one spelling and `AccountStore` can key
 * accounts by it. An address typed without a scheme (`oscar.example.org`) is read as https — or
 * as http where cleartext to that loopback host is allowed, so `10.0.2.2:8080` reaches a local
 * backend in a debug build.
 */
object ServerUrl {
    private val cleartextHosts = setOf("localhost", "127.0.0.1", "10.0.2.2")

    /** `null` when the input is not an acceptable server origin. */
    fun normalize(
        raw: String,
        allowCleartextLoopback: Boolean = BuildConfig.DEBUG,
    ): String? {
        val text = raw.trim()
        if (text.isEmpty() || text.any { it.isWhitespace() }) return null
        val hasScheme = text.contains("://")
        val uri =
            try {
                URI(if (hasScheme) text else "https://$text")
            } catch (e: URISyntaxException) {
                return null
            }
        val host = uri.host?.lowercase()?.takeIf { it.isNotEmpty() } ?: return null
        val cleartextAllowed = allowCleartextLoopback && host in cleartextHosts
        val scheme = if (!hasScheme && cleartextAllowed) "http" else uri.scheme?.lowercase() ?: return null
        if (scheme != "https" && !(scheme == "http" && cleartextAllowed)) return null
        if (uri.rawUserInfo != null || uri.rawQuery != null || uri.rawFragment != null) return null
        if (uri.rawPath.isNotEmpty() && uri.rawPath != "/") return null
        if (uri.isOpaque) return null
        val defaultPort = if (scheme == "https") 443 else 80
        val port = uri.port.takeIf { it != -1 && it != defaultPort }
        return buildString {
            append(scheme).append("://").append(host)
            if (port != null) append(':').append(port)
        }
    }
}
