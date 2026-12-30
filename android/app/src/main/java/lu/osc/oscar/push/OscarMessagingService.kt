package lu.osc.oscar.push

import android.Manifest
import android.app.PendingIntent
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import lu.osc.oscar.MainActivity
import lu.osc.oscar.OscarApplication
import lu.osc.oscar.R
import lu.osc.oscar.domain.PushRouting
import java.util.concurrent.atomic.AtomicInteger

/**
 * Foreground delivery of FCM messages. In the background the system posts the
 * `notification` block itself and the tap lands in [MainActivity] with the
 * `data` keys as intent extras — the same extras this service attaches (plus
 * [EXTRA_ACCOUNT_ID], which the Activity otherwise derives from `instanceId`).
 */
class OscarMessagingService : FirebaseMessagingService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    override fun onNewToken(token: String) {
        val container = (application as? OscarApplication)?.container ?: return
        scope.launch { container.pushRegistrar.registerEverywhere(token) }
    }

    override fun onMessageReceived(message: RemoteMessage) {
        val title = message.notification?.title ?: message.data["title"] ?: "Oscar"
        val body = message.notification?.body ?: message.data["body"] ?: return
        // Incident details must not appear on a device that isn't signed in to the sending
        // server: a push whose instance matches no account (or has none, from an old backend)
        // is dropped. This callback runs on Firebase's worker thread; the store read is in memory.
        val container = (application as? OscarApplication)?.container ?: return
        val instanceId = PushRouting.instanceId(message.data) ?: return
        val account = container.accountStore.byInstance(instanceId) ?: return

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            return
        }

        NotificationChannels.ensure(this)
        val tap =
            Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
                putExtra(EXTRA_ACCOUNT_ID, account.id)
                putExtra(PushRouting.KEY_INSTANCE_ID, instanceId)
                message.data[PushRouting.KEY_TARGET_SCREEN]?.let { putExtra(PushRouting.KEY_TARGET_SCREEN, it) }
                message.data[PushRouting.KEY_ALARM_ID]?.let { putExtra(PushRouting.KEY_ALARM_ID, it) }
                message.data[PushRouting.KEY_ACTIVITY_ID]?.let { putExtra(PushRouting.KEY_ACTIVITY_ID, it) }
            }
        val requestCode = nextId.incrementAndGet()
        val pending =
            PendingIntent.getActivity(
                this,
                requestCode,
                tap,
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
        val notification =
            NotificationCompat
                .Builder(this, NotificationChannels.DEFAULT)
                .setSmallIcon(R.drawable.ic_stat_notification)
                .setContentTitle(title)
                .setContentText(body)
                .setStyle(NotificationCompat.BigTextStyle().bigText(body))
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setAutoCancel(true)
                .setContentIntent(pending)
                .build()
        NotificationManagerCompat.from(this).notify(requestCode, notification)
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    companion object {
        /** The local account the push belongs to; the tap switches to it before routing. */
        const val EXTRA_ACCOUNT_ID = "lu.osc.oscar.ACCOUNT_ID"

        private val nextId = AtomicInteger(1000)
    }
}
