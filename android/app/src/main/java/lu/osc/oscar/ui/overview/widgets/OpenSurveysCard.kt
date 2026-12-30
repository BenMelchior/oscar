package lu.osc.oscar.ui.overview.widgets

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.outlined.Group
import androidx.compose.material.icons.outlined.Schedule
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.OpenSurveyItem
import lu.osc.oscar.data.model.ParticipantState
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.OverviewDashboard
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState

/** "Offene Umfragen" — open attendance surveys of the user's groups with inline answers. */
@Composable
fun OpenSurveysCard(
    surveys: Loadable<List<OpenSurveyItem>>,
    pendingId: String?,
    error: String?,
    onOpen: (String) -> Unit,
    onRespond: (String, String) -> Unit,
) {
    DashboardSection(OverviewDashboard.WIDGET_LABELS[OverviewDashboard.ACTIVITY_SURVEYS] ?: "Offene Umfragen") {
        when (surveys) {
            Loadable.Loading -> {
                LoadingState(message = null)
            }

            is Loadable.Error -> {
                ErrorState(surveys.message)
            }

            is Loadable.Success -> {
                val items = surveys.data
                if (items.isEmpty()) {
                    Text(
                        "Keine offenen Umfragen",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(vertical = 8.dp),
                    )
                } else {
                    Column {
                        items.forEachIndexed { index, item ->
                            SurveyRow(
                                item = item,
                                pending = pendingId == item.id,
                                onOpen = onOpen,
                                onRespond = onRespond,
                            )
                            if (index < items.lastIndex) {
                                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                            }
                        }
                    }
                }
            }
        }
        if (error != null) {
            Text(
                error,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.error,
                modifier = Modifier.padding(top = 8.dp),
            )
        }
    }
}

@Composable
private fun SurveyRow(
    item: OpenSurveyItem,
    pending: Boolean,
    onOpen: (String) -> Unit,
    onRespond: (String, String) -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().clickable { onOpen(item.id) },
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(item.categoryName, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
            DetailLine(Icons.Outlined.Schedule, Formatters.formatActivityTimeRange(item.startAt, item.endAt))
            DetailLine(Icons.Outlined.Group, item.groupName)
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SurveyAnswerButton(
                label = "Anmelden",
                icon = Icons.Filled.Check,
                answer = ParticipantState.PRESENT,
                selected = item.myState == ParticipantState.PRESENT,
                enabled = !pending,
                onClick = { onRespond(item.id, it) },
                modifier = Modifier.weight(1f),
            )
            SurveyAnswerButton(
                label = "Abmelden",
                icon = Icons.Filled.Close,
                answer = ParticipantState.EXCUSED,
                selected = item.myState == ParticipantState.EXCUSED,
                enabled = !pending,
                onClick = { onRespond(item.id, it) },
                modifier = Modifier.weight(1f),
            )
        }
    }
}

@Composable
private fun DetailLine(
    icon: ImageVector,
    text: String,
) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Icon(
            icon,
            contentDescription = null,
            modifier = Modifier.size(16.dp),
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            text,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * Green Anmelden / red Abmelden, same tones as the web dashboard: the current answer is filled
 * with white text, the other outlined in its colour (lighter shade on dark surfaces, ≥ 4.5:1).
 */
@Composable
private fun SurveyAnswerButton(
    label: String,
    icon: ImageVector,
    answer: String,
    selected: Boolean,
    enabled: Boolean,
    onClick: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val dark = MaterialTheme.colorScheme.surface.luminance() < 0.5f
    val fill = if (answer == ParticipantState.PRESENT) EMERALD_700 else RED_700
    val outline =
        when {
            answer == ParticipantState.PRESENT && dark -> EMERALD_400
            answer == ParticipantState.PRESENT -> EMERALD_700
            dark -> RED_400
            else -> RED_700
        }
    val content: @Composable () -> Unit = {
        Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp))
        Spacer(Modifier.width(6.dp))
        Text(label, fontWeight = FontWeight.SemiBold)
    }
    if (selected) {
        Button(
            onClick = { onClick(answer) },
            enabled = enabled,
            modifier = modifier,
            colors = ButtonDefaults.buttonColors(containerColor = fill, contentColor = Color.White),
        ) { content() }
    } else {
        OutlinedButton(
            onClick = { onClick(answer) },
            enabled = enabled,
            modifier = modifier,
            border = BorderStroke(1.dp, outline.copy(alpha = 0.6f)),
            colors = ButtonDefaults.outlinedButtonColors(contentColor = outline),
        ) { content() }
    }
}

// Tailwind emerald/red shades the web uses for these buttons.
private val EMERALD_700 = Color(0xFF047857)
private val EMERALD_400 = Color(0xFF34D399)
private val RED_700 = Color(0xFFB91C1C)
private val RED_400 = Color(0xFFF87171)
