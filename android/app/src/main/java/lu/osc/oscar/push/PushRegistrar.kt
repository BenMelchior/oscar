package lu.osc.oscar.push

import android.content.Context
import android.os.Build
import android.util.Log
import androidx.core.app.NotificationManagerCompat
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessaging
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import lu.osc.oscar.BuildConfig
import lu.osc.oscar.data.AccountStore
import lu.osc.oscar.data.ApiException
import lu.osc.oscar.data.ClientRegistry
import lu.osc.oscar.data.model.RegisterPushTokenRequest
import lu.osc.oscar.data.model.ServerAccount
import java.io.IOException
import kotlin.coroutines.resume

/**
 * Obtains the FCM token and posts it to `POST /api/auth/me/push-token` on every signed-in
 * server. One phone token is valid on N backends (device rows are per backend), provided every
 * backend uses the same Firebase project — see README "Mehrere Server".
 *
 * Without `app/google-services.json` Firebase never initialises; [isAvailable] is
 * then false and registration is skipped silently (SPEC.md behaviour 8). The
 * `POST_NOTIFICATIONS` runtime prompt belongs to the Activity, not here.
 */
class PushRegistrar(
    context: Context,
    private val accountStore: AccountStore,
    private val registry: ClientRegistry,
) {
    private val appContext = context.applicationContext

    private val lock = Mutex()

    /** Account id → the token that server currently holds for this device. */
    private val registered = mutableMapOf<String, String>()

    /** Accounts being removed: a token refresh in that window must not re-register them. */
    private val removing = mutableSetOf<String>()

    fun isAvailable(): Boolean = FirebaseApp.getApps(appContext).isNotEmpty()

    fun notificationsEnabled(): Boolean = NotificationManagerCompat.from(appContext).areNotificationsEnabled()

    /**
     * Registers the device on every account that has a session and isn't waiting for a new
     * login. Called after restore, after every sign-in and when FCM rotates the token
     * ([token] from `onNewToken`, otherwise fetched). Skips when Firebase is missing or
     * notifications are off.
     */
    suspend fun registerEverywhere(token: String? = null) {
        if (!isAvailable()) {
            Log.i(TAG, "Firebase not configured, skipping push registration")
            return
        }
        if (!notificationsEnabled()) {
            Log.i(TAG, "Notifications disabled, skipping push registration")
            return
        }
        val current = token ?: fetchToken() ?: return
        for (account in accountStore.accounts) {
            if (account.needsReauth) continue
            register(account, current)
        }
    }

    private suspend fun register(
        account: ServerAccount,
        token: String,
    ) {
        lock.withLock {
            if (account.id in removing || registered[account.id] == token) return
        }
        val client = registry.client(account)
        if (!client.hasSession()) return
        try {
            client.registerPushToken(
                RegisterPushTokenRequest(
                    token = token,
                    platform = "android",
                    appVersion = BuildConfig.VERSION_NAME,
                    deviceName = Build.MODEL,
                ),
            )
            lock.withLock { registered[account.id] = token }
        } catch (e: ApiException) {
            Log.w(TAG, "Push token registration on ${account.host} rejected: ${e.message}")
        } catch (e: IOException) {
            Log.w(TAG, "Push token registration on ${account.host} failed", e)
        }
    }

    /**
     * `DELETE /api/auth/me/push-token` on that server, while its access token is still valid
     * (otherwise the row stays owned by this user and the next one cannot register the phone).
     * The FCM token itself stays: other accounts may still use it, see [deleteTokenIfNoAccounts].
     */
    suspend fun unregister(accountId: String) {
        lock.withLock {
            removing.add(accountId)
            registered.remove(accountId)
        }
        if (!isAvailable()) return
        val account = accountStore.byId(accountId) ?: return
        val client = registry.client(account)
        if (!client.hasSession()) return
        val token = fetchToken() ?: return
        try {
            client.unregisterPushToken(token)
        } catch (e: ApiException) {
            Log.w(TAG, "Removing the push token on ${account.host} was rejected: ${e.message}")
        } catch (e: IOException) {
            Log.w(TAG, "Removing the push token on ${account.host} failed", e)
        }
    }

    /** The server refused the account's refresh: its registration is forgotten locally only. */
    suspend fun forget(accountId: String) {
        lock.withLock {
            registered.remove(accountId)
            removing.remove(accountId)
        }
    }

    /**
     * After the last account is gone the device's FCM token is deleted, so the previous user's
     * alarms stop arriving on a shared phone. The servers prune their rows on the next send
     * (`UNREGISTERED`); the next sign-in gets a fresh token.
     */
    suspend fun deleteTokenIfNoAccounts() {
        if (accountStore.accounts.isNotEmpty()) return
        lock.withLock {
            registered.clear()
            removing.clear()
        }
        if (!isAvailable()) return
        suspendCancellableCoroutine { continuation ->
            FirebaseMessaging.getInstance().deleteToken().addOnCompleteListener { task ->
                if (!task.isSuccessful) Log.w(TAG, "Deleting the FCM token failed", task.exception)
                if (continuation.isActive) continuation.resume(Unit)
            }
        }
    }

    private suspend fun fetchToken(): String? =
        suspendCancellableCoroutine { continuation ->
            FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
                if (!continuation.isActive) return@addOnCompleteListener
                if (task.isSuccessful) {
                    continuation.resume(task.result)
                } else {
                    Log.w(TAG, "Fetching the FCM token failed", task.exception)
                    continuation.resume(null)
                }
            }
        }

    private companion object {
        const val TAG = "PushRegistrar"
    }
}
