package lu.osc.oscar.ui.calendar

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lu.osc.oscar.data.model.CalendarEvent
import lu.osc.oscar.data.model.CalendarListItem
import lu.osc.oscar.domain.CalendarDates
import lu.osc.oscar.domain.CalendarLayout
import lu.osc.oscar.ui.theme.LocalOscarColors
import java.time.LocalDate

private const val MAX_CHIPS = 3

/** `MonthView.tsx`: 42 cells, out-of-month muted, today ringed, three chips and "+n weitere". */
@Composable
fun MonthGrid(
    anchor: LocalDate,
    days: List<LocalDate>,
    events: List<CalendarEvent>,
    calendarById: Map<String, CalendarListItem>,
    canCreate: Boolean,
    onEventClick: (CalendarEvent) -> Unit,
    onDayClick: (LocalDate) -> Unit,
    onMoreClick: (LocalDate) -> Unit,
) {
    val cells = remember(events, days) { CalendarLayout.monthCells(events, days) }
    val today = LocalDate.now()
    val extras = LocalOscarColors.current

    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth()) {
            CalendarDates.WEEKDAY_SHORT.forEach { label ->
                Text(
                    label,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.weight(1f).padding(vertical = 6.dp),
                )
            }
        }
        days.chunked(7).forEachIndexed { rowIndex, week ->
            Row(Modifier.fillMaxWidth()) {
                week.forEachIndexed { colIndex, day ->
                    val index = rowIndex * 7 + colIndex
                    val inMonth = day.month == anchor.month && day.year == anchor.year
                    val isToday = day == today
                    val dayEvents = cells.getOrElse(index) { emptyList() }
                    val shown = dayEvents.take(MAX_CHIPS)
                    val more = dayEvents.size - shown.size
                    Column(
                        modifier =
                            Modifier
                                .weight(1f)
                                .heightIn(min = 92.dp)
                                .border(0.5.dp, extras.separator)
                                .background(
                                    when {
                                        isToday -> extras.primarySoft.copy(alpha = 0.35f)
                                        !inMonth -> extras.surfaceMuted.copy(alpha = 0.5f)
                                        else -> Color.Transparent
                                    },
                                ).then(if (canCreate) Modifier.clickable { onDayClick(day) } else Modifier)
                                .padding(2.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Box(
                            Modifier
                                .size(22.dp)
                                .background(
                                    if (isToday) MaterialTheme.colorScheme.primary else Color.Transparent,
                                    CircleShape,
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                day.dayOfMonth.toString(),
                                fontSize = 11.sp,
                                lineHeight = 12.sp,
                                fontWeight = if (isToday || inMonth) FontWeight.Medium else FontWeight.Normal,
                                color =
                                    when {
                                        isToday -> MaterialTheme.colorScheme.onPrimary
                                        inMonth -> MaterialTheme.colorScheme.onSurface
                                        else -> MaterialTheme.colorScheme.onSurfaceVariant
                                    },
                            )
                        }
                        shown.forEach { event ->
                            EventChip(
                                event = event,
                                calendar = calendarById[event.calendarId],
                                onClick = { onEventClick(event) },
                            )
                        }
                        if (more > 0) {
                            Text(
                                "+$more weitere",
                                fontSize = 10.sp,
                                lineHeight = 12.sp,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.clickable { onMoreClick(day) }.padding(horizontal = 2.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}
