package lu.osc.oscar.ui.overview.widgets

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ExpandLess
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.RosterUnit
import lu.osc.oscar.data.model.UnitRoster
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.RosterWeek
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState
import lu.osc.oscar.ui.components.ShiftAssignmentsList
import lu.osc.oscar.ui.components.StatusBadge

@Composable
fun RostersCard(
    units: Loadable<List<RosterUnit>>,
    filteredUnits: List<RosterUnit>,
    expandedUnits: Set<String>,
    unitRosters: Map<String, Loadable<UnitRoster>>,
    currentUserHandle: String?,
    onToggle: (String) -> Unit,
    onRetry: (String) -> Unit,
) {
    DashboardSection("Dienstpläne") {
        when (units) {
            Loadable.Loading -> {
                LoadingState(message = null)
            }

            is Loadable.Error -> {
                ErrorState(units.message)
            }

            is Loadable.Success -> {
                if (filteredUnits.isEmpty()) {
                    Text(
                        "Keine Fahrzeuge in deinen Einheiten.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    filteredUnits.forEach { unit ->
                        RosterUnitRow(
                            unit = unit,
                            expanded = unit.id in expandedUnits,
                            roster = unitRosters[unit.id],
                            currentUserHandle = currentUserHandle,
                            onToggle = { onToggle(unit.id) },
                            onRetry = { onRetry(unit.id) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun RosterUnitRow(
    unit: RosterUnit,
    expanded: Boolean,
    roster: Loadable<UnitRoster>?,
    currentUserHandle: String?,
    onToggle: () -> Unit,
    onRetry: () -> Unit,
) {
    Column(Modifier.fillMaxWidth()) {
        Column(
            Modifier.fillMaxWidth().clickable(onClick = onToggle).padding(vertical = 4.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    unit.name,
                    style = MaterialTheme.typography.bodyLarge,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f),
                )
                unit.currentShiftStatus?.let { StatusBadge(it) }
                Icon(
                    if (expanded) Icons.Filled.ExpandLess else Icons.Filled.ExpandMore,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            if (unit.currentShiftStatus == null) {
                Text(
                    "Keine aktive Schicht",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        if (expanded) {
            HorizontalDivider(Modifier.padding(vertical = 8.dp), color = MaterialTheme.colorScheme.outlineVariant)
            when (roster) {
                null, Loadable.Loading -> {
                    LoadingState(message = null)
                }

                is Loadable.Error -> {
                    ErrorState(roster.message, onRetry = onRetry)
                }

                is Loadable.Success -> {
                    val current = RosterWeek.findCurrentShift(roster.data.shifts)
                    if (current == null) {
                        Text(
                            "Keine aktive Schicht",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Text(
                                "${Formatters.formatTime(current.startAt)} – ${Formatters.formatTime(current.endAt)}",
                                style = MaterialTheme.typography.bodySmall,
                                fontWeight = FontWeight.SemiBold,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            ShiftAssignmentsList(
                                assignments = current.assignments,
                                currentUserHandle = currentUserHandle,
                            )
                        }
                    }
                }
            }
        }
    }
}
