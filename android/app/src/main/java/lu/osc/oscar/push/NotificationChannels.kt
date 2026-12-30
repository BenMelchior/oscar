package lu.osc.oscar.push

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context

/** The one channel the backend targets (`android.notification.channel_id = "default"`). */
object NotificationChannels {
    const val DEFAULT = "default"

    fun ensure(context: Context) {
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
        if (manager.getNotificationChannel(DEFAULT) != null) return
        val channel =
            NotificationChannel(DEFAULT, "Einsätze und Hinweise", NotificationManager.IMPORTANCE_HIGH).apply {
                description = "Neue Einsätze und Benachrichtigungen von Oscar"
                enableVibration(true)
                vibrationPattern = longArrayOf(0, 250, 250, 250)
            }
        manager.createNotificationChannel(channel)
    }
}
