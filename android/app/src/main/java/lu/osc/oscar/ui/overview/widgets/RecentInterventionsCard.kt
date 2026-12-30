package lu.osc.oscar.ui.overview.widgets

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.RecentInterventionItem
import lu.osc.oscar.domain.AlarmPermissions
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.OverviewDashboard

/** Hides itself while loading, on error and when empty — exactly like the Expo card. */
@Composable
fun RecentInterventionsCard(
    recent: Loadable<List<RecentInterventionItem>>,
    hours: Int,
    permissions: List<String>,
    onClick: (String) -> Unit,
) {
    val items = (recent as? Loadable.Success)?.data ?: return
    if (items.isEmpty()) return

    DashboardSection(OverviewDashboard.recentInterventionsTitle(hours)) {
        Column {
            items.forEachIndexed { index, intervention ->
                // Rows without detail access are not links (the page would answer 403).
                val canOpen = AlarmPermissions.canOpenIntervention(permissions, intervention.canViewDetails)
                Row(
                    modifier =
                        Modifier
                            .fillMaxWidth()
                            .then(if (canOpen) Modifier.clickable { onClick(intervention.id) } else Modifier)
                            .padding(vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            intervention.keyword?.trim()?.ifEmpty { null } ?: "Einsatz",
                            style = MaterialTheme.typography.bodyLarge,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            "${intervention.resourceCalled?.trim()?.ifEmpty {
                                null
                            } ?: "—"} · ${intervention.incidentNumber}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                if (index < items.lastIndex) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            }
        }
    }
}
