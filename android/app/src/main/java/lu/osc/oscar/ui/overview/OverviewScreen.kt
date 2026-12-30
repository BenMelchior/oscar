package lu.osc.oscar.ui.overview

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import kotlinx.coroutines.delay
import lu.osc.oscar.R
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.AlarmPermissions
import lu.osc.oscar.domain.AlarmResponseRounds
import lu.osc.oscar.domain.OverviewDashboard
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.alarmresponse.rememberNowMs
import lu.osc.oscar.ui.overview.widgets.CalendarWidgetCard
import lu.osc.oscar.ui.overview.widgets.CurrentShiftCard
import lu.osc.oscar.ui.overview.widgets.InterventionStatsCard
import lu.osc.oscar.ui.overview.widgets.OpenResponseRoundsCard
import lu.osc.oscar.ui.overview.widgets.OpenSurveysCard
import lu.osc.oscar.ui.overview.widgets.RecentInterventionsCard
import lu.osc.oscar.ui.overview.widgets.RostersCard

private const val POLL_INTERVAL_MS = 60_000L

/** Port of `OverviewScreen.tsx`: widgets in the user's order, 60 s polling while resumed, pull-to-refresh. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OverviewScreen(
    user: User,
    onRefreshUser: () -> Unit,
    onOpenIntervention: (String) -> Unit,
    onOpenActivitySurvey: (String) -> Unit = {},
    viewModel: OverviewViewModel = viewModel(factory = AppViewModelFactory),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val canViewAll = "rosters:view_all" in user.permissions
    val canReadCalendars = "calendars:read" in user.permissions
    val canReadAlarms = AlarmPermissions.canViewAlarms(user.permissions)
    val showsSurveys =
        OverviewDashboard
            .parse(user.overviewDashboardWidgets)
            .any { it.id == OverviewDashboard.ACTIVITY_SURVEYS && it.visible }

    LaunchedEffect(user.overviewRostersExpanded) {
        viewModel.seedRostersExpanded(user.overviewRostersExpanded) { unit ->
            !canViewAll || user.entityNames.isEmpty() ||
                (unit.entityName != null && unit.entityName in user.entityNames)
        }
    }
    LaunchedEffect(canReadAlarms, canReadCalendars, showsSurveys) {
        // No-op on the first composition (start() loads everything); on re-entry it refreshes
        // the surveys so an answer given on the survey screen shows immediately.
        viewModel.refreshSurveysIfStarted(showsSurveys)
        viewModel.start(canReadAlarms, canReadCalendars, showsSurveys)
    }

    // Rounds drop out at `respondUntil` on the client clock (no push or SSE on expiry); derived,
    // so the per-second tick only recomposes when the list actually changes.
    val now by rememberNowMs()
    val openRounds by remember { derivedStateOf { AlarmResponseRounds.open(state.openRounds, now) } }

    val lifecycleOwner = LocalLifecycleOwner.current
    LaunchedEffect(lifecycleOwner, canReadAlarms, canReadCalendars, showsSurveys) {
        lifecycleOwner.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
                delay(POLL_INTERVAL_MS)
                viewModel.refreshLive(canReadAlarms, canReadCalendars, showsSurveys)
            }
        }
    }

    val units =
        state.units.dataOrNull.orEmpty().let { all ->
            if (canViewAll && user.entityNames.isNotEmpty()) {
                all.filter { it.entityName != null && it.entityName in user.entityNames }
            } else {
                all
            }
        }
    val widgets =
        OverviewDashboard
            .visibleWidgets(
                OverviewDashboard.parse(user.overviewDashboardWidgets),
                canReadCalendars = canReadCalendars,
                canReadAlarms = canReadAlarms,
            ).filterNot { state.isWidgetEmpty(it.id) }

    // Widgets that finish loading appear above the first card (the current shift, an open round).
    // A LazyColumn keeps its first visible item in place, which would scroll the new card off the
    // top; while the list sits at the top, keep it there instead.
    val listState = rememberLazyListState()
    val firstKey = if (openRounds.isNotEmpty()) "open-response-rounds" else widgets.firstOrNull()?.id
    val lastFirstKey = remember { arrayOfNulls<String>(1) }
    SideEffect {
        if (firstKey != lastFirstKey[0]) {
            val atTop = listState.firstVisibleItemIndex == 0 && listState.firstVisibleItemScrollOffset == 0
            if (atTop) listState.requestScrollToItem(0)
            lastFirstKey[0] = firstKey
        }
    }

    PullToRefreshBox(
        isRefreshing = state.isRefreshing,
        onRefresh = {
            onRefreshUser()
            viewModel.refreshAll(canReadAlarms, canReadCalendars, showsSurveys)
        },
        modifier = Modifier.fillMaxSize(),
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            state = listState,
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            // Pinned above the user's widgets; hides itself when there is no open round.
            if (openRounds.isNotEmpty()) {
                item(key = "open-response-rounds") {
                    OpenResponseRoundsCard(
                        rounds = openRounds,
                        pendingId = state.roundPendingId,
                        error = state.roundError,
                        onRespond = viewModel::respondToRound,
                    )
                }
            }
            widgets.forEach { widget ->
                item(key = widget.id) {
                    when (widget.id) {
                        OverviewDashboard.CURRENT_SHIFT -> {
                            CurrentShiftCard(
                                shift = state.currentShift,
                                currentUserHandle = user.handle,
                            )
                        }

                        OverviewDashboard.CALENDAR -> {
                            CalendarWidgetCard(calendars = state.calendars)
                        }

                        OverviewDashboard.INTERVENTION_STATS -> {
                            InterventionStatsCard(
                                stats = state.stats,
                                onPeriodClick = viewModel::openStats,
                            )
                        }

                        OverviewDashboard.RECENT_INTERVENTIONS -> {
                            RecentInterventionsCard(
                                recent = state.recent,
                                hours = user.recentInterventionsHours,
                                permissions = user.permissions,
                                onClick = onOpenIntervention,
                            )
                        }

                        OverviewDashboard.ROSTERS -> {
                            RostersCard(
                                units = state.units,
                                filteredUnits = units,
                                expandedUnits = state.expandedUnits,
                                unitRosters = state.unitRosters,
                                currentUserHandle = user.handle,
                                onToggle = viewModel::toggleUnit,
                                onRetry = viewModel::retryUnit,
                            )
                        }

                        OverviewDashboard.ACTIVITY_SURVEYS -> {
                            OpenSurveysCard(
                                surveys = state.openSurveys,
                                pendingId = state.surveyPendingId,
                                error = state.surveyError,
                                onOpen = onOpenActivitySurvey,
                                onRespond = viewModel::respondToSurvey,
                            )
                        }
                    }
                }
            }
        }
    }

    val period = state.statsPeriod
    if (period != null) {
        InterventionStatsByUnitSheet(
            period = period,
            data = state.statsByUnit,
            canViewAll = canViewAll,
            entityNames = user.entityNames,
            onDismiss = viewModel::closeStats,
            onRetry = { viewModel.openStats(period) },
        )
    }
}
