package lu.osc.oscar.ui.navigation

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navDeepLink
import androidx.navigation.toRoute
import lu.osc.oscar.AppContainer
import lu.osc.oscar.data.model.DemoInfo
import lu.osc.oscar.data.model.ServerAccount
import lu.osc.oscar.data.model.User
import lu.osc.oscar.ui.MainScaffold
import lu.osc.oscar.ui.activities.ActivitySurveyScreen
import lu.osc.oscar.ui.alarmresponse.AlarmResponseOverlay
import lu.osc.oscar.ui.calendar.CalendarScreen
import lu.osc.oscar.ui.interventions.InterventionDetailScreen
import lu.osc.oscar.ui.interventions.InterventionListScreen
import lu.osc.oscar.ui.login.SessionViewModel
import lu.osc.oscar.ui.overview.OverviewScreen
import lu.osc.oscar.ui.rosters.RosterDetailScreen
import lu.osc.oscar.ui.rosters.RostersScreen
import lu.osc.oscar.ui.settings.AccountsScreen
import lu.osc.oscar.ui.settings.CalDavSettingsScreen
import lu.osc.oscar.ui.settings.DashboardSettingsScreen
import lu.osc.oscar.ui.settings.NotificationSettingsScreen
import lu.osc.oscar.ui.settings.OwnAuditLogScreen
import lu.osc.oscar.ui.settings.SettingsScreen
import lu.osc.oscar.ui.settings.TabBarSettingsScreen
import lu.osc.oscar.ui.shifts.ShiftsScreen
import java.time.LocalDate

/**
 * Signed-in navigation graph of one account; `OscarApp` keys it by the account id, so a switch
 * starts over with a fresh NavController and fresh ViewModels. OS deep links on a cold start are
 * handled by the NavController itself (it reads the Activity intent when the graph is set);
 * everything else arrives through [AppRouter.pending].
 */
@Composable
fun OscarNavHost(
    user: User,
    account: ServerAccount,
    avatar: ByteArray?,
    sessionViewModel: SessionViewModel,
    container: AppContainer,
) {
    val navController = rememberNavController()
    val router = container.router
    val selectedTab by router.selectedTab.collectAsStateWithLifecycle()
    val barTabs by router.barTabs.collectAsStateWithLifecycle()
    val pending by router.pending.collectAsStateWithLifecycle()
    val sessionState by sessionViewModel.state.collectAsStateWithLifecycle()
    val context = LocalContext.current

    // Declared before the pending handler, so a request already sees the user's bar.
    LaunchedEffect(user.mobileTabBar) {
        router.setBarTabs(MainTab.barFromIds(user.mobileTabBar))
    }
    LaunchedEffect(pending) {
        val request = pending ?: return@LaunchedEffect
        when (request) {
            is PendingNavigation.OpenIntervention -> {
                // Already showing this alarm (say its 403 state under the overlay): replace the
                // entry, so a fresh view model loads with the access a "coming" answer granted.
                val current = navController.currentBackStackEntry
                if (current?.destination?.hasRoute<InterventionDetail>() == true &&
                    current.toRoute<InterventionDetail>().alarmId == request.alarmId
                ) {
                    navController.popBackStack()
                }
                // Einsätze hidden from the bar: show it off-bar under the detail, like iOS does.
                if (MainTab.INTERVENTIONS !in router.barTabs.value) router.selectTab(MainTab.INTERVENTIONS)
                navController.navigate(InterventionDetail(request.alarmId))
            }

            is PendingNavigation.SelectTab -> {
                navController.popBackStack(Main, inclusive = false)
                router.selectTab(request.tab)
            }

            is PendingNavigation.OpenActivitySurvey -> {
                router.selectTab(MainTab.OVERVIEW)
                navController.navigate(ActivitySurvey(request.activityId))
            }

            is PendingNavigation.DeepLink -> {
                val uri = Uri.parse(request.uri)
                if (navController.graph.hasDeepLink(uri)) navController.navigate(uri)
            }
        }
        router.consume(request)
    }

    // The feedback overlay sits above every destination, so it covers whatever screen is open.
    Box(Modifier.fillMaxSize()) {
        OscarNavGraph(
            navController = navController,
            user = user,
            account = account,
            accounts = sessionState.accounts,
            demo = sessionState.activeDemo,
            avatar = avatar,
            sessionViewModel = sessionViewModel,
            router = router,
            selectedTab = selectedTab,
            barTabs = barTabs,
            onOpenExternalMap = { url -> context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) },
        )
        AlarmResponseOverlay(permissions = user.permissions)
    }
}

@Composable
private fun OscarNavGraph(
    navController: NavHostController,
    user: User,
    account: ServerAccount,
    accounts: List<ServerAccount>,
    demo: DemoInfo?,
    avatar: ByteArray?,
    sessionViewModel: SessionViewModel,
    router: AppRouter,
    selectedTab: MainTab,
    barTabs: List<MainTab>,
    onOpenExternalMap: (String) -> Unit,
) {
    NavHost(navController = navController, startDestination = Main) {
        composable<Main> {
            // Back from a page outside the bar returns to the bar tab it was opened from.
            BackHandler(enabled = selectedTab !in barTabs) { router.backToBar() }
            MainScaffold(
                selectedTab = selectedTab,
                barTabs = barTabs,
                onTabSelected = router::selectTab,
                avatar = avatar,
                otherAccounts = accounts.filter { it.id != account.id },
                onOpenSettings = { navController.navigate(Settings) },
                onSwitchAccount = { sessionViewModel.switchTo(it) },
                onSignOut = sessionViewModel::signOut,
                demo = demo,
            ) { tab ->
                when (tab) {
                    MainTab.OVERVIEW -> {
                        OverviewScreen(
                            user = user,
                            onRefreshUser = sessionViewModel::refreshUser,
                            onOpenIntervention = { navController.navigate(InterventionDetail(it)) },
                            onOpenActivitySurvey = { navController.navigate(ActivitySurvey(it)) },
                        )
                    }

                    MainTab.SHIFTS -> {
                        ShiftsScreen(user = user)
                    }

                    MainTab.ROSTERS -> {
                        RostersScreen(
                            user = user,
                            onOpenUnit = { navController.navigate(RosterDetail(unitId = it, focusOnCurrent = true)) },
                        )
                    }

                    MainTab.INTERVENTIONS -> {
                        InterventionListScreen(
                            user = user,
                            isDemo = demo != null,
                            onOpenIntervention = { navController.navigate(InterventionDetail(it)) },
                        )
                    }

                    MainTab.CALENDAR -> {
                        CalendarScreen()
                    }
                }
            }
        }
        composable<InterventionDetail>(
            deepLinks = listOf(navDeepLink<InterventionDetail>(basePath = "oscar://interventions")),
        ) { entry ->
            val route = entry.toRoute<InterventionDetail>()
            InterventionDetailScreen(
                alarmId = route.alarmId,
                user = user,
                onBack = { navController.popBackStack() },
                onOpenExternalMap = onOpenExternalMap,
            )
        }
        composable<RosterDetail>(
            deepLinks = listOf(navDeepLink<RosterDetail>(basePath = "oscar://rosters")),
        ) { entry ->
            val route = entry.toRoute<RosterDetail>()
            RosterDetailScreen(
                unitId = route.unitId,
                focusOnCurrent = route.focusOnCurrent,
                user = user,
                onBack = { navController.popBackStack() },
                initialDay = route.initialDay?.let { runCatching { LocalDate.parse(it) }.getOrNull() },
                onSwitchUnit = { id, day ->
                    // Replaces this roster instead of stacking it, so Back returns to the list.
                    navController.navigate(
                        RosterDetail(unitId = id, focusOnCurrent = true, initialDay = day.toString()),
                    ) {
                        popUpTo<RosterDetail> { inclusive = true }
                    }
                },
            )
        }
        composable<ActivitySurvey>(
            deepLinks = listOf(navDeepLink<ActivitySurvey>(basePath = "oscar://activities")),
        ) { entry ->
            val route = entry.toRoute<ActivitySurvey>()
            ActivitySurveyScreen(
                activityId = route.activityId,
                user = user,
                onBack = { navController.popBackStack() },
            )
        }
        composable<Settings> {
            SettingsScreen(
                user = user,
                avatar = avatar,
                onUserUpdated = sessionViewModel::updateUser,
                onAvatarChanged = sessionViewModel::reloadAvatar,
                onAccountDeleted = sessionViewModel::accountDeleted,
                onBack = { navController.popBackStack() },
                onOpenDashboardSettings = { navController.navigate(DashboardSettings) },
                onOpenTabBarSettings = { navController.navigate(TabBarSettings) },
                onOpenNotificationSettings = { navController.navigate(NotificationSettings) },
                onOpenCalDavSettings = { navController.navigate(CalDavSettings) },
                onOpenAccounts = { navController.navigate(Accounts) },
                onOpenAuditLog = { navController.navigate(OwnAuditLog) },
            )
        }
        composable<Accounts> {
            AccountsScreen(
                accounts = accounts,
                activeId = account.id,
                onBack = { navController.popBackStack() },
                onSwitch = { sessionViewModel.switchTo(it) },
                onRemove = sessionViewModel::removeAccount,
                onAdd = sessionViewModel::addAccount,
            )
        }
        composable<DashboardSettings> {
            DashboardSettingsScreen(
                user = user,
                onUserUpdated = sessionViewModel::updateUser,
                onBack = { navController.popBackStack() },
            )
        }
        composable<TabBarSettings> {
            TabBarSettingsScreen(
                user = user,
                onUserUpdated = sessionViewModel::updateUser,
                onBack = { navController.popBackStack() },
            )
        }
        composable<NotificationSettings> {
            NotificationSettingsScreen(user = user, onBack = { navController.popBackStack() })
        }
        composable<OwnAuditLog> {
            OwnAuditLogScreen(onBack = { navController.popBackStack() })
        }
        composable<CalDavSettings> {
            CalDavSettingsScreen(user = user, onBack = { navController.popBackStack() })
        }
    }
}
