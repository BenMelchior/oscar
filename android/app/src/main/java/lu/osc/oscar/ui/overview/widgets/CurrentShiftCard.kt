package lu.osc.oscar.ui.overview.widgets

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.ShiftListItem
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState
import lu.osc.oscar.ui.components.ShiftAssignmentsList

/** "Aktuelle Schicht" — always shows the crew. */
@Composable
fun CurrentShiftCard(
    shift: Loadable<ShiftListItem?>,
    currentUserHandle: String?,
) {
    DashboardSection("Aktuelle Schicht") {
        when (shift) {
            Loadable.Loading -> {
                LoadingState(message = null)
            }

            is Loadable.Error -> {
                ErrorState(shift.message)
            }

            is Loadable.Success -> {
                val current = shift.data
                if (current == null) {
                    Text(
                        "Keine aktuelle Schicht.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else {
                    Column(
                        Modifier.fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text(
                            current.unit.name,
                            style = MaterialTheme.typography.bodyLarge,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            "${Formatters.formatDateTime(
                                current.shift.startAt,
                            )} – ${Formatters.formatDateTime(current.shift.endAt)}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    HorizontalDivider(
                        Modifier.padding(vertical = 8.dp),
                        color = MaterialTheme.colorScheme.outlineVariant,
                    )
                    ShiftAssignmentsList(
                        assignments = current.shift.assignments,
                        currentUserHandle = currentUserHandle,
                    )
                }
            }
        }
    }
}
