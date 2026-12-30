package lu.osc.oscar.ui.rosters

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState
import lu.osc.oscar.ui.components.OscarCard
import lu.osc.oscar.ui.components.StatusBadge

/** `RostersScreen.tsx`: all units, filtered to own entities unless "Alle Fahrzeuge anzeigen". */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RostersScreen(
    user: User,
    onOpenUnit: (String) -> Unit,
    viewModel: RostersViewModel = viewModel(factory = AppViewModelFactory),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { viewModel.start() }
    val canViewAll = "rosters:view_all" in user.permissions

    PullToRefreshBox(
        isRefreshing = state.isRefreshing,
        onRefresh = viewModel::refresh,
        modifier = Modifier.fillMaxSize(),
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (canViewAll) {
                item(key = "switch") {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Switch(checked = state.showAll, onCheckedChange = viewModel::setShowAll)
                        Text(
                            "Alle Fahrzeuge anzeigen",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
            when (val units = state.units) {
                Loadable.Loading -> {
                    item { LoadingState() }
                }

                is Loadable.Error -> {
                    item { ErrorState(units.message, onRetry = viewModel::retry) }
                }

                is Loadable.Success -> {
                    val filtered =
                        if (canViewAll && !state.showAll && user.entityNames.isNotEmpty()) {
                            units.data.filter { it.entityName != null && it.entityName in user.entityNames }
                        } else {
                            units.data
                        }
                    items(filtered, key = { it.id }) { unit ->
                        OscarCard(modifier = Modifier.clickable { onOpenUnit(unit.id) }) {
                            Row(
                                Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Text(
                                    unit.name,
                                    style = MaterialTheme.typography.bodyLarge,
                                    fontWeight = FontWeight.Bold,
                                    modifier = Modifier.weight(1f),
                                )
                                unit.currentShiftStatus?.let { StatusBadge(it) }
                            }
                            if (unit.currentShiftStatus == null) {
                                Text(
                                    "Keine aktive Schicht",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.padding(top = 4.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
