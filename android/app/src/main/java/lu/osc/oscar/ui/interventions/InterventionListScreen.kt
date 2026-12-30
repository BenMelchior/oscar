package lu.osc.oscar.ui.interventions

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.model.InterventionListItem
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.AlarmPermissions
import lu.osc.oscar.domain.InterventionGrouping
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.components.BrandButton
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState
import lu.osc.oscar.ui.components.OscarCard
import lu.osc.oscar.ui.components.SectionHeader

/**
 * Intervention list, gated by `alarms:see_own` / `alarms:see_all`. A member
 * without either permission gets an explicit notice rather than an empty
 * list that reads as a loading bug. Rows open the detail only with `alarms:view_details`.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun InterventionListScreen(
    user: User,
    onOpenIntervention: (String) -> Unit,
    /** The active server is a public demo: offers "Demo-Alarm auslösen". */
    isDemo: Boolean = false,
    viewModel: InterventionListViewModel = viewModel(factory = AppViewModelFactory),
) {
    val canView = AlarmPermissions.canViewAlarms(user.permissions)

    if (!canView) {
        Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
            Text("Dir fehlt die Berechtigung, Einsätze zu sehen.", color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        return
    }

    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { viewModel.start() }
    val sections = remember(state.items) { InterventionGrouping.sections(state.items) }
    val listState = rememberLazyListState()
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(state.demoAlarmMessage) {
        val message = state.demoAlarmMessage ?: return@LaunchedEffect
        viewModel.consumeDemoAlarmMessage()
        snackbar.showSnackbar(message)
    }

    // Load the next page when the footer scrolls into view (`onEndReached`).
    val nearEnd by remember {
        derivedStateOf {
            val info = listState.layoutInfo
            val last = info.visibleItemsInfo.lastOrNull()?.index ?: -1
            info.totalItemsCount > 0 && last >= info.totalItemsCount - 1
        }
    }
    LaunchedEffect(nearEnd, state.canLoadMore) {
        if (nearEnd && state.canLoadMore) viewModel.loadMore()
    }

    PullToRefreshBox(
        isRefreshing = state.isRefreshing,
        onRefresh = viewModel::refresh,
        modifier = Modifier.fillMaxSize(),
    ) {
        when (val initial = state.initial) {
            Loadable.Loading -> {
                LoadingState(modifier = Modifier.fillMaxSize())
            }

            is Loadable.Error -> {
                ErrorState(initial.message, onRetry = viewModel::retry, modifier = Modifier.fillMaxSize())
            }

            is Loadable.Success -> {
                LazyColumn(
                    state = listState,
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
                ) {
                    if (isDemo) {
                        item(key = "demo-alarm") {
                            BrandButton(
                                label = "Demo-Alarm auslösen",
                                onClick = viewModel::triggerDemoAlarm,
                                loading = state.isTriggeringDemoAlarm,
                                modifier = Modifier.padding(bottom = 12.dp),
                            )
                        }
                    }
                    if (sections.isEmpty()) {
                        item(key = "empty") {
                            OscarCard {
                                Text(
                                    "Keine Einsätze gefunden.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }
                    sections.forEachIndexed { index, section ->
                        item(key = "header-${section.dateKey}") {
                            if (index > 0) {
                                HorizontalDivider(
                                    Modifier.padding(top = 12.dp, bottom = 12.dp),
                                    color = MaterialTheme.colorScheme.outlineVariant,
                                )
                            }
                            SectionHeader(section.title)
                        }
                        item(key = "section-${section.dateKey}") {
                            InterventionTable(
                                items = section.items,
                                canOpen = { AlarmPermissions.canOpenIntervention(user.permissions, it.canViewDetails) },
                                onClick = onOpenIntervention,
                            )
                        }
                    }
                    item(key = "footer") {
                        Column(
                            Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 8.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            when {
                                state.isLoadingMore -> {
                                    CircularProgressIndicator()
                                }

                                state.loadMoreError != null -> {
                                    ErrorState(
                                        state.loadMoreError ?: "",
                                        onRetry = viewModel::loadMore,
                                    )
                                }

                                state.canLoadMore -> {
                                    TextButton(
                                        onClick = viewModel::loadMore,
                                    ) { Text("Weitere Einsätze laden") }
                                }
                            }
                            Text(
                                "${state.items.size} von ${state.total} Einsätzen",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }
        }
        SnackbarHost(snackbar, Modifier.align(Alignment.BottomCenter))
    }
}

@Composable
private fun InterventionTable(
    items: List<InterventionListItem>,
    canOpen: (InterventionListItem) -> Boolean,
    onClick: (String) -> Unit,
) {
    OscarCard(contentPadding = PaddingValues(0.dp)) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            HeaderCell("Uhrzeit", Modifier.width(56.dp))
            HeaderCell("Stichwort", Modifier.weight(1.2f))
            HeaderCell("Ortschaft", Modifier.weight(1f))
            HeaderCell("Einsatzmittel", Modifier.weight(1f))
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        items.forEachIndexed { index, intervention ->
            Row(
                Modifier
                    .fillMaxWidth()
                    .then(if (canOpen(intervention)) Modifier.clickable { onClick(intervention.id) } else Modifier)
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Cell(
                    InterventionGrouping.formatInterventionTime(intervention.alarmDatetime),
                    Modifier.width(56.dp),
                    FontWeight.Bold,
                )
                Cell(intervention.keyword ?: "-", Modifier.weight(1.2f), FontWeight.SemiBold)
                Cell(intervention.targetLocality ?: "-", Modifier.weight(1f), FontWeight.Medium)
                Cell(intervention.resourceCalled ?: "-", Modifier.weight(1f), FontWeight.Medium)
            }
            if (index < items.lastIndex) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        }
    }
}

@Composable
private fun HeaderCell(
    text: String,
    modifier: Modifier,
) {
    Text(
        text,
        modifier = modifier,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun Cell(
    text: String,
    modifier: Modifier,
    weight: FontWeight,
) {
    Text(text, modifier = modifier, fontSize = 12.sp, lineHeight = 16.sp, fontWeight = weight)
}
