package lu.osc.oscar.ui.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.OverviewDashboardWidget
import lu.osc.oscar.domain.OverviewDashboard

/** Widget order with up/down buttons (the Expo list drags; buttons are the accessible baseline). */
@Composable
fun DashboardWidgetOrderList(
    widgets: List<OverviewDashboardWidget>,
    onMove: (fromIndex: Int, toIndex: Int) -> Unit,
) {
    Column {
        widgets.forEachIndexed { index, widget ->
            Row(
                Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    OverviewDashboard.WIDGET_LABELS[widget.id] ?: widget.id,
                    style = MaterialTheme.typography.bodyLarge,
                    modifier = Modifier.weight(1f),
                )
                IconButton(onClick = { onMove(index, index - 1) }, enabled = index > 0) {
                    Icon(Icons.Filled.KeyboardArrowUp, contentDescription = "Nach oben")
                }
                IconButton(onClick = { onMove(index, index + 1) }, enabled = index < widgets.lastIndex) {
                    Icon(Icons.Filled.KeyboardArrowDown, contentDescription = "Nach unten")
                }
            }
            if (index < widgets.lastIndex) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        }
    }
}
