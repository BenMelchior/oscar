package lu.osc.oscar.ui.calendar

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Repeat
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lu.osc.oscar.data.model.CalendarEvent
import lu.osc.oscar.data.model.CalendarListItem
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.ui.components.CalendarIcon
import lu.osc.oscar.ui.components.calendarColor

/** `EventChip` of `EventItems.tsx`: 15 % tint, 3 dp left bar, icon, time, summary, repeat glyph. */
@Composable
fun EventChip(
    event: CalendarEvent,
    calendar: CalendarListItem?,
    onClick: () -> Unit,
    showTime: Boolean = true,
    compact: Boolean = true,
    modifier: Modifier = Modifier,
) {
    val color = calendarColor(calendar?.color)
    val fontSize = if (compact) 11.sp else 14.sp
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .height(if (compact) 18.dp else 36.dp)
                .clip(RoundedCornerShape(4.dp))
                .background(color.copy(alpha = 0.15f))
                .clickable(onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        Box(Modifier.width(3.dp).fillMaxHeight().background(color))
        if (calendar != null) {
            CalendarIcon(
                icon = calendar.icon,
                color = color,
                size = if (compact) 10 else 14,
                modifier = Modifier.padding(start = 2.dp),
            )
        }
        if (showTime && !event.allDay) {
            Text(
                Formatters.formatTime(event.startAt),
                fontSize = fontSize,
                lineHeight = fontSize,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
            )
        }
        Text(
            event.summary,
            fontSize = fontSize,
            lineHeight = fontSize,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        if (event.isRecurring) {
            Icon(
                Icons.Filled.Repeat,
                contentDescription = "Wiederholt sich",
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.size(if (compact) 10.dp else 14.dp).padding(end = 1.dp),
            )
        }
    }
}
