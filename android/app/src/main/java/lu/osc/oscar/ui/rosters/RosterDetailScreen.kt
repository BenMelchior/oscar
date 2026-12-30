package lu.osc.oscar.ui.rosters

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.ChevronLeft
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.model.RosterShift
import lu.osc.oscar.data.model.RosterUnit
import lu.osc.oscar.data.model.UnitRoster
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.RosterWeek
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.components.AssignmentVariant
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState
import lu.osc.oscar.ui.components.OscarCard
import lu.osc.oscar.ui.components.ShiftAssignmentsList
import lu.osc.oscar.ui.components.StatusBadge
import lu.osc.oscar.ui.theme.LocalOscarColors
import java.time.LocalDate
import kotlin.math.abs

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RosterDetailScreen(
    unitId: String,
    focusOnCurrent: Boolean,
    user: User,
    onBack: () -> Unit,
    initialDay: LocalDate? = null,
    onSwitchUnit: (unitId: String, day: LocalDate) -> Unit = { _, _ -> },
    viewModel: RosterDetailViewModel = viewModel(factory = AppViewModelFactory),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(unitId) { viewModel.start(unitId, focusOnCurrent, initialDay) }

    val weekDates = remember(state.weekStart) { RosterWeek.weekDates(state.weekStart) }
    val roster = state.roster

    Scaffold(
        containerColor = Color.Transparent,
        topBar = {
            TopAppBar(
                title = {
                    RosterTitle(
                        title = roster.dataOrNull?.unit?.name ?: "Dienstplan",
                        unitId = unitId,
                        siblings = state.siblings,
                        onSelect = { id -> if (id != unitId) onSwitchUnit(id, state.selectedDay) },
                    )
                },
                navigationIcon = {
                    IconButton(
                        onClick = onBack,
                    ) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Zurück") }
                },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = Color.Transparent),
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            // Outside the scrolling content, so the week stays pinned while the day scrolls.
            WeekPicker(
                weekDates = weekDates,
                selectedDay = state.selectedDay,
                canGoPrevious = state.canGoToPreviousWeek,
                canGoNext = state.canGoToNextWeek,
                isEnabled = { RosterWeek.isInPager(it, state.pagerAnchor) },
                onSelectDay = viewModel::selectDay,
                onPrevious = viewModel::previousWeek,
                onNext = viewModel::nextWeek,
                onToday = viewModel::today,
                modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 8.dp),
            )
            when (roster) {
                Loadable.Loading, is Loadable.Error -> {
                    PullToRefreshBox(
                        isRefreshing = state.isRefreshing,
                        onRefresh = viewModel::refresh,
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                    ) {
                        LazyColumn(
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
                        ) {
                            item {
                                if (roster is Loadable.Error) {
                                    ErrorState(roster.message, onRetry = viewModel::retry)
                                } else {
                                    LoadingState()
                                }
                            }
                        }
                    }
                }

                is Loadable.Success -> {
                    RosterDayPager(
                        state = state,
                        roster = roster.data,
                        user = user,
                        onSelectPage = viewModel::selectPage,
                        onRefresh = viewModel::refresh,
                        onScrolledToCurrent = viewModel::scrolledToCurrent,
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                    )
                }
            }
        }
    }
}

/** One page per day around `pagerAnchor`; kept in step with `selectedDay` in both directions. */
@Composable
private fun RosterDayPager(
    state: RosterDetailUiState,
    roster: UnitRoster,
    user: User,
    onSelectPage: (Int) -> Unit,
    onRefresh: () -> Unit,
    onScrolledToCurrent: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val pagerState =
        rememberPagerState(initialPage = RosterWeek.pageForDay(state.selectedDay, state.pagerAnchor)) {
            RosterWeek.PAGER_PAGE_COUNT
        }

    // Swipes: only the settled page counts, so a drag released early changes nothing.
    LaunchedEffect(pagerState) {
        snapshotFlow { pagerState.settledPage }.collect { onSelectPage(it) }
    }

    // Chips, chevrons and "Heute": animate short hops, jump over anything past a week.
    LaunchedEffect(state.selectedDay) {
        val target = RosterWeek.pageForDay(state.selectedDay, state.pagerAnchor)
        if (target != pagerState.currentPage) {
            if (abs(target - pagerState.currentPage) > 7) {
                pagerState.scrollToPage(target)
            } else {
                pagerState.animateScrollToPage(target)
            }
        }
    }

    HorizontalPager(
        state = pagerState,
        modifier = modifier,
        key = { it },
        beyondViewportPageCount = 1,
    ) { page ->
        val day = RosterWeek.dayForPage(page, state.pagerAnchor)
        val shifts =
            remember(roster, day) {
                roster.shifts.filter { RosterWeek.shiftOverlapsDay(it.startAt, it.endAt, day) }
            }
        RosterDayPage(
            shifts = shifts,
            isRefreshing = state.isRefreshing,
            onRefresh = onRefresh,
            scrollToCurrent = state.scrollToCurrentPending && page == pagerState.settledPage,
            onScrolledToCurrent = onScrolledToCurrent,
            user = user,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun RosterDayPage(
    shifts: List<RosterShift>,
    isRefreshing: Boolean,
    onRefresh: () -> Unit,
    scrollToCurrent: Boolean,
    onScrolledToCurrent: () -> Unit,
    user: User,
) {
    val listState = rememberLazyListState()

    // Scroll the current shift into view once after the roster arrived (`pendingScrollRef` in the Expo screen).
    LaunchedEffect(scrollToCurrent, shifts) {
        if (!scrollToCurrent) return@LaunchedEffect
        val index = shifts.indexOfFirst { RosterWeek.isActive(it.startAt, it.endAt) }
        if (index >= 0) listState.animateScrollToItem(index)
        onScrolledToCurrent()
    }

    PullToRefreshBox(
        isRefreshing = isRefreshing,
        onRefresh = onRefresh,
        modifier = Modifier.fillMaxSize(),
    ) {
        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (shifts.isEmpty()) {
                item(key = "empty") {
                    OscarCard {
                        Text(
                            "Keine Schichten an diesem Tag.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
            items(shifts, key = { it.id }) { shift -> ShiftCard(shift = shift, currentUserHandle = user.handle) }
        }
    }
}

@Composable
private fun WeekPicker(
    weekDates: List<LocalDate>,
    selectedDay: LocalDate,
    canGoPrevious: Boolean,
    canGoNext: Boolean,
    isEnabled: (LocalDate) -> Boolean,
    onSelectDay: (LocalDate) -> Unit,
    onPrevious: () -> Unit,
    onNext: () -> Unit,
    onToday: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val extras = LocalOscarColors.current
    OscarCard(modifier = modifier) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = onPrevious, enabled = canGoPrevious) {
                Icon(Icons.Filled.ChevronLeft, contentDescription = "Vorherige Woche")
            }
            Text(
                "${Formatters.formatDate(weekDates.first())} - ${Formatters.formatDate(weekDates.last())}",
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            )
            TextButton(onClick = onToday) { Text("Heute") }
            IconButton(onClick = onNext, enabled = canGoNext) {
                Icon(Icons.Filled.ChevronRight, contentDescription = "Nächste Woche")
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            weekDates.forEachIndexed { index, day ->
                val selected = day == selectedDay
                val enabled = isEnabled(day)
                Column(
                    modifier =
                        Modifier
                            .weight(1f)
                            .alpha(if (enabled) 1f else 0.4f)
                            .clip(RoundedCornerShape(10.dp))
                            .background(
                                if (selected) extras.primarySoft else MaterialTheme.colorScheme.surfaceContainer,
                            ).border(
                                1.dp,
                                if (selected) MaterialTheme.colorScheme.primary else extras.border,
                                RoundedCornerShape(10.dp),
                            ).clickable(enabled = enabled) { onSelectDay(day) }
                            .padding(vertical = 6.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Text(
                        RosterWeek.DAY_NAMES[index],
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.Bold,
                        color =
                            if (selected) {
                                MaterialTheme.colorScheme.primary
                            } else {
                                MaterialTheme.colorScheme.onSurfaceVariant
                            },
                    )
                    Text(
                        Formatters.formatShortDate(day),
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.SemiBold,
                        color =
                            if (selected) {
                                MaterialTheme.colorScheme.primary
                            } else {
                                MaterialTheme.colorScheme.onSurface
                            },
                    )
                }
            }
        }
    }
}

@Composable
private fun ShiftCard(
    shift: RosterShift,
    currentUserHandle: String?,
) {
    val isActive = RosterWeek.isActive(shift.startAt, shift.endAt)
    OscarCard(border = if (isActive) BorderStroke(2.dp, MaterialTheme.colorScheme.primary) else null) {
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                "${Formatters.formatTime(shift.startAt)} - ${Formatters.formatTime(shift.endAt)}",
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.weight(1f),
            )
            StatusBadge(shift.status)
        }
        if (isActive) {
            Text(
                "AKTUELLE SCHICHT",
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.Bold,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(top = 4.dp),
            )
        }
        ShiftAssignmentsList(
            assignments = shift.assignments,
            currentUserHandle = currentUserHandle,
            variant = AssignmentVariant.DETAIL,
            modifier = Modifier.padding(top = 8.dp),
        )
    }
}

/** The title opens the other rosters of the same organisation; plain text when there are none. */
@Composable
private fun RosterTitle(
    title: String,
    unitId: String,
    siblings: List<RosterUnit>,
    onSelect: (String) -> Unit,
) {
    if (siblings.size <= 1) {
        Text(title)
        return
    }
    var menuOpen by remember { mutableStateOf(false) }
    Box {
        Row(
            Modifier.clip(RoundedCornerShape(8.dp)).clickable { menuOpen = true },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(title)
            Icon(Icons.Filled.ArrowDropDown, contentDescription = "Dienstplan wechseln")
        }
        DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
            siblings.forEach { sibling ->
                DropdownMenuItem(
                    text = { Text(sibling.name) },
                    trailingIcon = {
                        if (sibling.id == unitId) Icon(Icons.Filled.Check, contentDescription = "Ausgewählt")
                    },
                    onClick = {
                        menuOpen = false
                        onSelect(sibling.id)
                    },
                )
            }
        }
    }
}
