package lu.osc.oscar.ui.shifts

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.ShiftBlocks
import lu.osc.oscar.domain.ShiftContiguousBlock
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState
import lu.osc.oscar.ui.components.OscarCard
import lu.osc.oscar.ui.components.ShiftAssignmentsList
import lu.osc.oscar.ui.components.StatusBadge
import lu.osc.oscar.ui.theme.LocalOscarColors

/** `ShiftsScreen.tsx`: contiguous blocks with day headings, same-team rows merged, tap to show staff. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ShiftsScreen(
    user: User,
    viewModel: ShiftsViewModel = viewModel(factory = AppViewModelFactory),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { viewModel.start() }

    PullToRefreshBox(
        isRefreshing = state.isRefreshing,
        onRefresh = viewModel::refresh,
        modifier = Modifier.fillMaxSize(),
    ) {
        when (val shifts = state.shifts) {
            Loadable.Loading -> {
                LoadingState(modifier = Modifier.fillMaxSize())
            }

            is Loadable.Error -> {
                ErrorState(shifts.message, onRetry = viewModel::retry, modifier = Modifier.fillMaxSize())
            }

            is Loadable.Success -> {
                val blocks = remember(shifts.data) { ShiftBlocks.groupContiguousShiftBlocks(shifts.data) }
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    if (blocks.isEmpty()) {
                        item {
                            OscarCard {
                                Text(
                                    "Keine Schichten.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }
                    blocks.forEachIndexed { index, block ->
                        val anchor = ShiftBlocks.blockCalendarAnchor(block)
                        val previous = if (index > 0) ShiftBlocks.blockCalendarAnchor(blocks[index - 1]) else null
                        val showHeading =
                            index == 0 || (previous != null && !ShiftBlocks.sameLocalCalendarDay(anchor, previous))
                        val blockKey = block.segments.joinToString("-") { it.shift.id }
                        if (showHeading) {
                            item(key = "heading-$blockKey") {
                                Text(
                                    Formatters.formatShiftDayHeading(anchor),
                                    style = MaterialTheme.typography.labelMedium,
                                    fontWeight = FontWeight.Bold,
                                    modifier = Modifier.padding(top = 12.dp),
                                )
                            }
                        }
                        item(key = blockKey) {
                            ShiftBlockCard(
                                block = block,
                                blockKey = blockKey,
                                expandedRows = state.expandedRows,
                                currentUserHandle = user.handle,
                                onToggleRow = viewModel::toggleRow,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ShiftBlockCard(
    block: ShiftContiguousBlock,
    blockKey: String,
    expandedRows: Set<String>,
    currentUserHandle: String?,
    onToggleRow: (String) -> Unit,
) {
    val rows = remember(block) { ShiftBlocks.mergeSameTeamContiguousRows(block.segments) }
    val startIso =
        block.segments
            .first()
            .shift.startAt
    val endIso =
        block.segments
            .last()
            .shift.endAt
    val extras = LocalOscarColors.current

    OscarCard {
        Text(block.unit.name, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.Bold)
        Text(
            "${Formatters.formatDateTime(startIso)} - ${Formatters.formatDateTime(endIso)}",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(top = 4.dp),
        )
        Spacer(Modifier.height(12.dp))
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            rows.forEach { row ->
                val rowKey = "$blockKey:${row.rowKey}"
                val expanded = rowKey in expandedRows
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    border = BorderStroke(1.dp, extras.separator),
                    modifier = Modifier.fillMaxWidth().clickable { onToggleRow(rowKey) },
                ) {
                    Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                "${Formatters.formatTime(row.startAt)} - ${Formatters.formatTime(row.endAt)}",
                                style = MaterialTheme.typography.labelMedium,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.weight(1f),
                            )
                            StatusBadge(row.status)
                        }
                        if (expanded) {
                            ShiftAssignmentsList(assignments = row.assignments, currentUserHandle = currentUserHandle)
                        }
                    }
                }
            }
        }
        Text(
            "Zeile antippen, um Personal einzublenden",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(top = 8.dp),
        )
    }
}
