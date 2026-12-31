package lu.osc.oscar.data

import kotlinx.coroutines.CancellationException
import lu.osc.oscar.data.model.InstanceInfo
import lu.osc.oscar.data.model.ServerAccount

/** What the login's address field leads to. */
data class ResolvedServer(
    /** `null` when an API address was entered and the backend does not report its web app. */
    val webUrl: String?,
    val apiUrl: String,
    val info: InstanceInfo,
)

/** The web app's `/.well-known/oscar.json`. */
sealed interface ServerDiscovery {
    /** No such file: not a web app, or one from before it existed. */
    data object Absent : ServerDiscovery

    /** [apiUrl] as written; `null` or blank means the API shares the web app's origin. */
    data class Found(
        val apiUrl: String?,
    ) : ServerDiscovery
}

/** The two requests a resolution makes; `ClientRegistry` is the real one. */
interface ServerNetwork {
    suspend fun discovery(webUrl: String): ServerDiscovery

    suspend fun instanceInfo(baseUrl: String): InstanceInfo
}

/**
 * From the address people know — the web app's — to the API. The web app publishes the API's
 * origin in `/.well-known/oscar.json`; the API names its web app in `/api/public/instance`. Both
 * have to point at each other, so a web page cannot send the app to someone else's API. An
 * address without that file is taken as the API itself, which is how local development and
 * older instances keep working. Same rules as `ServerResolver` on iOS.
 */
class ServerResolver(
    private val network: ServerNetwork,
    private val normalize: (String) -> String? = { ServerUrl.normalize(it) },
) {
    /**
     * [address] is a normalised origin. Throws [ApiException] with [NOT_CONFIRMED] when the web
     * app names an API that does not name it back, and whatever the instance request throws.
     */
    suspend fun resolve(address: String): ResolvedServer {
        val found =
            when (val discovery = network.discovery(address)) {
                ServerDiscovery.Absent -> {
                    // No discovery file: the address is the API's.
                    val info = network.instanceInfo(address)
                    return ResolvedServer(webUrl = info.webUrl?.let(normalize), apiUrl = address, info = info)
                }

                is ServerDiscovery.Found -> {
                    discovery
                }
            }
        val api = apiOrigin(found.apiUrl, web = address) ?: throw ApiException(NOT_CONFIRMED_STATUS, NOT_CONFIRMED)
        val info = network.instanceInfo(api)
        if (!confirms(info, web = address)) throw ApiException(NOT_CONFIRMED_STATUS, NOT_CONFIRMED)
        return ResolvedServer(webUrl = address, apiUrl = api, info = info)
    }

    /**
     * Where the API of [account] lives now, when its web app names another origin than the stored
     * one and that origin is the same instance. `null` in every other case: no web address
     * stored, nothing changed, web app unreachable, another instance.
     */
    suspend fun relocatedApi(account: ServerAccount): String? {
        val web = account.webUrl ?: return null
        val found = network.discovery(web) as? ServerDiscovery.Found ?: return null
        val api = apiOrigin(found.apiUrl, web) ?: return null
        if (api == account.baseUrl) return null
        val info =
            try {
                network.instanceInfo(api)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                return null
            }
        return api.takeIf { info.id == account.instanceId && confirms(info, web) }
    }

    private fun apiOrigin(
        apiUrl: String?,
        web: String,
    ): String? = if (apiUrl.isNullOrBlank()) web else normalize(apiUrl)

    private fun confirms(
        info: InstanceInfo,
        web: String,
    ): Boolean = info.webUrl?.let(normalize) == web

    companion object {
        const val NOT_CONFIRMED =
            "Die Instanz bestätigt diese Adresse nicht. " +
                "Prüfe die Schreibweise oder frage die Administration deiner Instanz."
        private const val NOT_CONFIRMED_STATUS = 502
    }
}
