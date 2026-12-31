package lu.osc.oscar.data

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import lu.osc.oscar.data.model.InstanceInfo
import lu.osc.oscar.data.model.ServerAccount
import okhttp3.OkHttpClient

/**
 * One [ApiClient] per account, kept for the app's lifetime: every client owns the in-memory
 * access token of its server, and a background account's client must survive a switch so a push
 * tap can come back to it. Clients share the HTTP connection pool and the [TokenStore].
 */
class ClientRegistry(
    private val tokenStore: TokenStore,
    private val http: OkHttpClient = OkHttpClient(),
    private val io: CoroutineDispatcher = Dispatchers.IO,
    /** Forwards every client's forced sign-out; lives as long as the registry (the process). */
    private val scope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Default),
) : ServerNetwork {
    private val clients = mutableMapOf<String, ApiClient>()
    private val forwarders = mutableMapOf<String, Job>()

    private val _forcedSignOut = MutableSharedFlow<String>(extraBufferCapacity = 8)

    /** The account id whose session is gone for good (refresh refused or revoked). */
    val forcedSignOut: SharedFlow<String> = _forcedSignOut.asSharedFlow()

    private val _unreachable = MutableSharedFlow<String>(extraBufferCapacity = 8)

    /** The account id whose server a request could not reach; see [ApiClient.unreachable]. */
    val unreachable: SharedFlow<String> = _unreachable.asSharedFlow()

    @Synchronized
    fun client(account: ServerAccount): ApiClient =
        clients.getOrPut(account.id) {
            newClient(account.id, account.baseUrl).also { client ->
                forwarders[account.id] =
                    scope.launch {
                        launch { client.forcedSignOut.collect { _forcedSignOut.emit(it) } }
                        launch { client.unreachable.collect { _unreachable.emit(it) } }
                    }
            }
        }

    /** Forgets the cached client, e.g. when the account is removed or re-logged with a new token. */
    @Synchronized
    fun drop(id: String) {
        clients.remove(id)
        forwarders.remove(id)?.cancel()
    }

    /** A client that is not cached: the login steps use one until the account is stored. */
    fun newClient(
        accountId: String,
        baseUrl: String,
    ): ApiClient = ApiClient(accountId, baseUrl, tokenStore, http, io)

    /** Moves the refresh token a login client stored under its temporary id to the account's id. */
    suspend fun adoptSession(
        from: String,
        to: String,
    ) {
        withContext(io) {
            tokenStore.refreshToken(from)?.let { tokenStore.setRefreshToken(to, it) }
            tokenStore.clear(from)
        }
    }

    /** The server step: identity of the server at [baseUrl], no account involved. */
    override suspend fun instanceInfo(baseUrl: String): InstanceInfo = ApiClient.instanceInfo(baseUrl, http, io)

    override suspend fun discovery(webUrl: String): ServerDiscovery = ApiClient.discovery(webUrl, http, io)
}
