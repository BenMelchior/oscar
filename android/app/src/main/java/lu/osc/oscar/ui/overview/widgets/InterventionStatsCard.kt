package lu.osc.oscar.ui.overview.widgets

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lu.osc.oscar.data.model.InterventionStats
import lu.osc.oscar.domain.InterventionStatsChart
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState

@Composable
fun InterventionStatsCard(
    stats: Loadable<InterventionStats>,
    onPeriodClick: (String) -> Unit,
) {
    DashboardSection("Einsatzstatistik") {
        when (stats) {
            Loadable.Loading -> {
                LoadingState(message = null)
            }

            is Loadable.Error -> {
                ErrorState(stats.message)
            }

            is Loadable.Success -> {
                Row(
                    Modifier.fillMaxWidth().padding(vertical = 8.dp).height(64.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    StatCell(stats.data.today, "today", Modifier.weight(1f), onPeriodClick)
                    VerticalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                    StatCell(stats.data.thisWeek, "week", Modifier.weight(1f), onPeriodClick)
                    VerticalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                    StatCell(stats.data.thisMonth, "month", Modifier.weight(1f), onPeriodClick)
                }
            }
        }
    }
}

@Composable
private fun StatCell(
    value: Int,
    period: String,
    modifier: Modifier,
    onClick: (String) -> Unit,
) {
    val label = InterventionStatsChart.PERIOD_LABELS.getValue(period)
    Column(
        modifier = modifier.clickable { onClick(period) }.padding(vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(value.toString(), fontSize = 32.sp, lineHeight = 36.sp, fontWeight = FontWeight.Bold)
        Text(
            label,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
    }
}
