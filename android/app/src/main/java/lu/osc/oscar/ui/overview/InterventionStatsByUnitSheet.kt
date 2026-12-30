package lu.osc.oscar.ui.overview

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.InterventionStatsByUnitResponse
import lu.osc.oscar.domain.InterventionPieSlice
import lu.osc.oscar.domain.InterventionStatsChart
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState
import lu.osc.oscar.ui.components.calendarColor

/** `InterventionStatsByUnitModal.tsx` as a Material bottom sheet. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun InterventionStatsByUnitSheet(
    period: String,
    data: Loadable<InterventionStatsByUnitResponse>,
    canViewAll: Boolean,
    entityNames: List<String>,
    onDismiss: () -> Unit,
    onRetry: () -> Unit,
) {
    ModalBottomSheet(onDismissRequest = onDismiss, containerColor = MaterialTheme.colorScheme.background) {
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(
                    rememberScrollState(),
                ).padding(horizontal = 16.dp)
                .padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                InterventionStatsChart.PERIOD_LABELS[period] ?: "Einsatzstatistik",
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.Bold,
            )
            when (data) {
                Loadable.Loading -> {
                    LoadingState()
                }

                is Loadable.Error -> {
                    ErrorState(data.message, onRetry = onRetry)
                }

                is Loadable.Success -> {
                    Text(
                        "${data.data.total} Einsätze gesamt",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    val units =
                        remember(data.data, canViewAll, entityNames) {
                            InterventionStatsChart.filterUnitsByEntity(data.data.units, canViewAll, entityNames)
                        }
                    val slices = remember(units) { InterventionStatsChart.buildSlices(units) }
                    when {
                        units.isEmpty() -> {
                            CenteredHint("Keine Fahrzeuge gefunden")
                        }

                        slices.isEmpty() -> {
                            CenteredHint("Keine Einsätze in diesem Zeitraum")
                        }

                        else -> {
                            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { PieChart(slices) }
                            PieLegend(slices)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun CenteredHint(text: String) {
    Box(Modifier.fillMaxWidth().padding(vertical = 24.dp), contentAlignment = Alignment.Center) {
        Text(text, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
private fun PieLegend(slices: List<InterventionPieSlice>) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        slices.forEach { slice ->
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.Top,
            ) {
                Box(Modifier.padding(top = 4.dp).size(12.dp).background(calendarColor(slice.color), CircleShape))
                Column(Modifier.weight(1f)) {
                    Text(slice.label, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
                    slice.sublabel?.let {
                        Text(
                            it,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                Text(
                    "${slice.value} (${InterventionStatsChart.formatPiePercentage(slice.percentage)}%)",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}
