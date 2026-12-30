package lu.osc.oscar.ui.overview.widgets

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CalendarToday
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.OverviewCalendarEvent
import lu.osc.oscar.data.model.OverviewCalendarsPayload
import lu.osc.oscar.domain.CalendarDates
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.ui.components.CalendarIcon
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState
import lu.osc.oscar.ui.components.calendarColor
import lu.osc.oscar.ui.theme.LocalOscarColors
import java.time.LocalDate
import java.time.ZoneId

/** An event with its feed's name, color and icon (`CalendarEventView` in `utils/calendar.ts`). */
data class OverviewEventView(
    val event: OverviewCalendarEvent,
    val feedName: String,
    val feedColor: String,
    val feedIcon: String,
)

/** All feeds merged, sorted by start, grouped by local day (`groupCalendarEvents`). */
fun groupOverviewEvents(
    payload: OverviewCalendarsPayload,
    zone: ZoneId = ZoneId.systemDefault(),
): List<Pair<LocalDate, List<OverviewEventView>>> {
    val all =
        payload.calendars
            .flatMap { feed ->
                feed.events.map { OverviewEventView(it, feed.name, feed.color, feed.icon) }
            }.sortedBy { Formatters.epochMillis(it.event.startAt) ?: Long.MAX_VALUE }
    val byDay = LinkedHashMap<LocalDate, MutableList<OverviewEventView>>()
    for (view in all) {
        val day = CalendarDates.boundary(view.event.startAt, view.event.allDay, zone)?.toLocalDate() ?: continue
        byDay.getOrPut(day) { mutableListOf() } += view
    }
    return byDay.entries.sortedBy { it.key }.map { it.key to it.value.toList() }
}

private fun formatOverviewEventTime(event: OverviewCalendarEvent): String =
    if (event.allDay) "Ganztägig" else "${Formatters.formatTime(event.startAt)} – ${Formatters.formatTime(event.endAt)}"

@Composable
fun CalendarWidgetCard(calendars: Loadable<OverviewCalendarsPayload>) {
    DashboardSection("Kalender") {
        when (calendars) {
            Loadable.Loading -> {
                LoadingState()
            }

            is Loadable.Error -> {
                ErrorState(calendars.message)
            }

            is Loadable.Success -> {
                val grouped = remember(calendars.data) { groupOverviewEvents(calendars.data) }
                if (grouped.isEmpty()) {
                    Column(
                        Modifier.fillMaxWidth().padding(vertical = 16.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            Icons.Outlined.CalendarToday,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(36.dp),
                        )
                        Text(
                            "Keine Termine im gewählten Zeitraum",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } else {
                    CalendarEventsColumn(grouped = grouped, showFeedName = calendars.data.calendars.size > 1)
                }
            }
        }
    }
}

@Composable
fun CalendarEventsColumn(
    grouped: List<Pair<LocalDate, List<OverviewEventView>>>,
    showFeedName: Boolean,
) {
    val extras = LocalOscarColors.current
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        grouped.forEach { (day, events) ->
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    Formatters.formatDayLabel(day),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                events.forEach { view ->
                    val accent = calendarColor(view.feedColor)
                    Row(
                        modifier =
                            Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(extras.surfaceMuted)
                                .border(0.5.dp, extras.separator, RoundedCornerShape(10.dp)),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Box(Modifier.width(4.dp).fillMaxWidth().background(accent))
                        Box(
                            Modifier
                                .padding(
                                    top = 9.dp,
                                    bottom = 8.dp,
                                ).size(28.dp)
                                .clip(RoundedCornerShape(8.dp))
                                .background(accent.copy(alpha = 0.13f)),
                            contentAlignment = Alignment.Center,
                        ) {
                            CalendarIcon(icon = view.feedIcon, color = accent, size = 14)
                        }
                        Column(
                            Modifier.weight(1f).padding(top = 8.dp, bottom = 8.dp, end = 8.dp),
                            verticalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            Text(
                                view.event.summary,
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                formatOverviewEventTime(view.event),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            view.event.location?.takeIf { it.isNotBlank() }?.let {
                                Text(
                                    it,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            if (showFeedName) {
                                Text(
                                    view.feedName,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.85f),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
