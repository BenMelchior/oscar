package lu.osc.oscar

import android.Manifest
import android.annotation.SuppressLint
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.runtime.getValue
import androidx.core.content.ContextCompat
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import lu.osc.oscar.domain.PushRouting
import lu.osc.oscar.domain.PushTarget
import lu.osc.oscar.push.OscarMessagingService
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.OscarApp
import lu.osc.oscar.ui.components.OscarBackground
import lu.osc.oscar.ui.login.SessionEvent
import lu.osc.oscar.ui.login.SessionViewModel
import lu.osc.oscar.ui.navigation.PendingNavigation
import lu.osc.oscar.ui.theme.OscarTheme

class MainActivity : ComponentActivity() {
    private val container: AppContainer get() = (application as OscarApplication).container

    private val sessionViewModel: SessionViewModel by viewModels { AppViewModelFactory }

    // Lint sees androidx.fragment 1.1.0, pulled in transitively by play-services and never used:
    // this is a ComponentActivity, which owns the result registry itself, not a FragmentActivity.

    /** `POST_NOTIFICATIONS` is runtime on API 33+; whatever the answer, registration runs and checks it. */
    @SuppressLint("InvalidFragmentVersionForActivityResult")
    private val notificationPermission =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) {
            lifecycleScope.launch { container.pushRegistrar.registerEverywhere() }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        installSplashScreen()
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // The single-session builds' token is not migrated (SPEC.md "Multi-server"); idempotent.
        lifecycleScope.launch(Dispatchers.IO) { container.tokenStore.deleteLegacy() }
        // A recreated Activity (rotation, dark mode) still holds the launch intent;
        // handling it again would replay the magic link and stack deep links.
        if (savedInstanceState == null) handleIntent(intent, coldStart = true)

        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                sessionViewModel.events.collect { event ->
                    when (event) {
                        SessionEvent.RegisterPush -> registerForPush()
                    }
                }
            }
        }
        // Every foreground reloads the open feedback rounds; an unanswered one shows the overlay.
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                sessionViewModel.refreshAlarmResponseRounds()
            }
        }

        setContent {
            val theme by container.themeStore.theme.collectAsStateWithLifecycle()
            OscarTheme(theme) {
                OscarBackground { OscarApp(sessionViewModel, container) }
            }
        }
    }

    /** launchMode is singleTask, so a second link or a notification tap arrives here, not in onCreate. */
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent, coldStart = false)
    }

    private fun handleIntent(
        intent: Intent?,
        coldStart: Boolean,
    ) {
        if (intent == null) return
        val data = intent.data
        var linkTarget: PushTarget? = null
        if (data != null && data.scheme == "oscar") {
            if (data.host == "verify") {
                // Magic links are not accepted through the custom scheme: any app can fire one,
                // and it would sign the user into someone else's account. Use the 6-digit code.
                intent.data = null
            } else if (data.host == "add-server") {
                // The QR code in the web app: fills in and checks the login's address field.
                // The user still signs in with email and code.
                data.getQueryParameter("url")?.takeIf { it.isNotBlank() }?.let(sessionViewModel::addServerFromLink)
                intent.data = null
            } else if (data.host == "alarm-response") {
                // Handled like the `AlarmResponse` push below: the detail under the overlay. A
                // cold start before the session is restored is covered by the sign-in refresh.
                linkTarget =
                    PushRouting.target(
                        mapOf(
                            PushRouting.KEY_TARGET_SCREEN to "AlarmResponse",
                            PushRouting.KEY_ALARM_ID to data.pathSegments.firstOrNull(),
                        ),
                    )
                if (linkTarget !is PushTarget.AlarmResponse) {
                    // No usable id: the overlay alone asks about the newest unanswered round.
                    sessionViewModel.refreshAlarmResponseRounds()
                }
                intent.data = null
            } else if (!coldStart) {
                // Cold-start links are consumed by the NavController from the Activity intent.
                container.router.push(PendingNavigation.DeepLink(data.toString()))
            }
        }

        val target =
            linkTarget ?: PushRouting.target(
                mapOf(
                    PushRouting.KEY_TARGET_SCREEN to intent.getStringExtra(PushRouting.KEY_TARGET_SCREEN),
                    PushRouting.KEY_ALARM_ID to intent.getStringExtra(PushRouting.KEY_ALARM_ID),
                    PushRouting.KEY_ACTIVITY_ID to intent.getStringExtra(PushRouting.KEY_ACTIVITY_ID),
                ),
            )
        // A push names its server. The service attaches the account id; a tap on a notification
        // the system posted while the app was in the background carries only the `instanceId`.
        // A push whose instance matches no account (or has none, from an old backend) is not
        // ours and is not routed — its ids belong to another server. Deep links are not pushes.
        // Switching to it resets the router, so it happens before the request below is queued.
        val pushAccountId =
            intent.getStringExtra(OscarMessagingService.EXTRA_ACCOUNT_ID)
                ?: PushRouting
                    .instanceId(
                        mapOf(PushRouting.KEY_INSTANCE_ID to intent.getStringExtra(PushRouting.KEY_INSTANCE_ID)),
                    )?.let { container.accountStore.byInstance(it)?.id }
        val isPush = linkTarget == null && target != PushTarget.None
        val routable =
            when {
                !isPush -> true
                pushAccountId == null -> false
                else -> sessionViewModel.handlePush(pushAccountId, target)
            }
        if (routable) sessionViewModel.deliver(target)
        // Extras are one-shot; a configuration change must not replay them.
        intent.removeExtra(PushRouting.KEY_TARGET_SCREEN)
        intent.removeExtra(PushRouting.KEY_ALARM_ID)
        intent.removeExtra(PushRouting.KEY_ACTIVITY_ID)
        intent.removeExtra(PushRouting.KEY_INSTANCE_ID)
        intent.removeExtra(OscarMessagingService.EXTRA_ACCOUNT_ID)
    }

    private fun registerForPush() {
        if (!container.pushRegistrar.isAvailable()) return
        val needsPrompt =
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) !=
                PackageManager.PERMISSION_GRANTED
        if (needsPrompt) {
            notificationPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
        } else {
            lifecycleScope.launch { container.pushRegistrar.registerEverywhere() }
        }
    }
}
