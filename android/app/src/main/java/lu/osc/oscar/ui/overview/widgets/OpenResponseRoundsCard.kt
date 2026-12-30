package lu.osc.oscar.ui.overview.widgets

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.AlarmResponseAnswer
import lu.osc.oscar.data.model.PendingAlarmResponse
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.ui.alarmresponse.ResponseCountBoxes
import lu.osc.oscar.ui.alarmresponse.alarmResponseAnswerColor

/**
 * `OpenResponseRoundsWidget.tsx`: pinned above the dashboard widgets while the user has open
 * feedback rounds. Counts without the rate, and the three answers with the own one highlighted;
 * the answer can be changed here as long as the round is open. [rounds] are the still-open ones
 * (the caller drops a round at its `respondUntil`); hidden when there is none.
 */
@Composable
fun OpenResponseRoundsCard(
    rounds: List<PendingAlarmResponse>,
    pendingId: String?,
    error: String?,
    onRespond: (alarmId: String, answer: String) -> Unit,
) {
    if (rounds.isEmpty()) return

    DashboardSection("Offene Rückmeldungen") {
        Column {
            rounds.forEachIndexed { index, round ->
                RoundRow(round = round, pending = pendingId == round.alarmId, onRespond = onRespond)
                if (index < rounds.lastIndex) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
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
private fun RoundRow(
    round: PendingAlarmResponse,
    pending: Boolean,
    onRespond: (String, String) -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                round.keyword?.trim()?.ifEmpty { null } ?: "Einsatz",
                style = MaterialTheme.typography.bodyLarge,
                fontWeight = FontWeight.SemiBold,
            )
            Text(
                listOfNotNull(
                    round.unitName?.trim()?.ifEmpty { null },
                    round.incidentNumber,
                    "bis ${Formatters.formatTime(round.respondUntil)}",
                ).joinToString(" · "),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        round.counts?.let { ResponseCountBoxes(counts = it) }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AlarmResponseAnswer.ALL.forEach { answer ->
                val selected = round.myAnswer == answer
                val idleContent = MaterialTheme.colorScheme.onSecondaryContainer
                Button(
                    onClick = { onRespond(round.alarmId, answer) },
                    enabled = !pending,
                    modifier = Modifier.weight(1f),
                    contentPadding = ButtonDefaults.TextButtonContentPadding,
                    colors =
                        ButtonDefaults.buttonColors(
                            containerColor =
                                if (selected) {
                                    alarmResponseAnswerColor(answer)
                                } else {
                                    MaterialTheme.colorScheme.secondaryContainer
                                },
                            contentColor = if (selected) Color.White else idleContent,
                        ),
                ) {
                    Text(AlarmResponseAnswer.buttonLabel(answer), maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}
