package lu.osc.oscar.ui.calendar

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.CalendarEvent
import lu.osc.oscar.data.model.CalendarListItem
import lu.osc.oscar.domain.CalendarDates
import lu.osc.oscar.domain.CalendarLayout
import java.time.LocalDate

/** `DayList.tsx`: seven headers, per-day sections, chips with time · location · calendar. */
@Composable
fun WeekDayList(
    days: List<LocalDate>,
    events: List<CalendarEvent>,
    calendarById: Map<String, CalendarListItem>,
    canCreate: Boolean,
    onEventClick: (CalendarEvent) -> Unit,
    onDayHeaderClick: (LocalDate) -> Unit,
) {
    val eventsByDay = remember(events, days) { CalendarLayout.dayLists(events, days) }
    val today = LocalDate.now()

    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
            days.forEachIndexed { index, day ->
                val isToday = day == today
                Column(
                    modifier =
                        Modifier
                            .weight(1f)
                            .then(if (canCreate) Modifier.clickable { onDayHeaderClick(day) } else Modifier)
                            .padding(vertical = 4.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Text(
                        CalendarDates.WEEKDAY_SHORT[index],
                        style = MaterialTheme.typography.labelSmall,
                        color =
                            if (isToday) {
                                MaterialTheme.colorScheme.primary
                            } else {
                                MaterialTheme.colorScheme.onSurfaceVariant
                            },
                    )
                    Box(
                        Modifier
                            .size(
                                28.dp,
                            ).background(
                                if (isToday) MaterialTheme.colorScheme.primary else Color.Transparent,
                                CircleShape,
                            ),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            day.dayOfMonth.toString(),
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.SemiBold,
                            color =
                                if (isToday) {
                                    MaterialTheme.colorScheme.onPrimary
                                } else {
                                    MaterialTheme.colorScheme.onSurface
                                },
                        )
                    }
                }
            }
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)

        val total = eventsByDay.sumOf { it.size }
        if (total == 0) {
            Column(
                Modifier.fillMaxWidth().padding(vertical = 48.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    Icons.Outlined.CalendarMonth,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.5f),
                    modifier = Modifier.size(32.dp),
                )
                Text(
                    "Keine Termine in dieser Woche.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            return
        }

        days.forEachIndexed { index, day ->
            val dayEvents = eventsByDay.getOrElse(index) { emptyList() }
            if (dayEvents.isEmpty()) return@forEachIndexed
            Column(
                Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    CalendarDates.formatDayHeading(day, today),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                dayEvents.forEach { event ->
                    val calendar = calendarById[event.calendarId]
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        EventChip(
                            event = event,
                            calendar = calendar,
                            onClick = { onEventClick(event) },
                            showTime = false,
                            compact = false,
                        )
                        val meta =
                            listOfNotNull(
                                CalendarDates.formatEventTime(event),
                                event.location?.takeIf { it.isNotBlank() },
                                calendar?.name,
                            ).joinToString(" · ")
                        Text(
                            meta,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(start = 8.dp),
                        )
                    }
                }
            }
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        }
    }
}
