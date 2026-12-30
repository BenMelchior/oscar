package lu.osc.oscar.ui.calendar

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.CalendarListItem
import lu.osc.oscar.ui.components.CalendarIcon
import lu.osc.oscar.ui.components.calendarColor

/** `CalendarSidebar.tsx` as a bottom sheet: tap a calendar to hide/show it for this session. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CalendarFilterSheet(
    calendars: List<CalendarListItem>,
    hidden: Set<String>,
    onToggle: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    ModalBottomSheet(onDismissRequest = onDismiss, containerColor = MaterialTheme.colorScheme.background) {
        Column(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp).padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                "Kalender",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.padding(bottom = 8.dp),
            )
            if (calendars.isEmpty()) {
                Text(
                    "Dir sind noch keine Kalender freigegeben.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            calendars.forEach { calendar ->
                val color = calendarColor(calendar.color)
                val visible = calendar.id !in hidden
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clickable {
                            onToggle(
                                calendar.id,
                            )
                        }.padding(horizontal = 8.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Box(
                        Modifier
                            .size(22.dp)
                            .background(
                                if (visible) color.copy(alpha = 0.15f) else Color.Transparent,
                                RoundedCornerShape(4.dp),
                            ).border(1.dp, color, RoundedCornerShape(4.dp)),
                        contentAlignment = Alignment.Center,
                    ) { CalendarIcon(icon = calendar.icon, color = color, size = 12) }
                    Text(
                        calendar.name,
                        style = MaterialTheme.typography.bodyMedium,
                        color =
                            if (visible) {
                                MaterialTheme.colorScheme.onSurface
                            } else {
                                MaterialTheme.colorScheme.onSurfaceVariant
                            },
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    val tag =
                        when {
                            calendar.isIcal -> "ICAL"
                            calendar.access == "read" -> "LESEN"
                            else -> null
                        }
                    if (tag != null) {
                        Text(
                            tag,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
    }
}
