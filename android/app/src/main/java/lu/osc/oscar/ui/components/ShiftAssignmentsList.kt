package lu.osc.oscar.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.RosterAssignment

/** Position → person rows, sorted by `position_order` (`ShiftAssignmentsList.tsx`). */
@Composable
fun ShiftAssignmentsList(
    assignments: List<RosterAssignment>,
    currentUserHandle: String?,
    variant: AssignmentVariant = AssignmentVariant.LIST,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        assignments.sortedBy { it.positionOrder }.forEach { assignment ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    assignment.positionName,
                    style = MaterialTheme.typography.bodySmall,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.weight(1f),
                )
                RosterAssignmentLabel(assignment = assignment, currentUserHandle = currentUserHandle, variant = variant)
            }
        }
    }
}
