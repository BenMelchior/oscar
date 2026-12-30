package lu.osc.oscar.ui.alarmresponse

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.model.AlarmResponseAnswer
import lu.osc.oscar.data.model.PendingAlarmResponse
import lu.osc.oscar.domain.AlarmResponseRounds
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.ui.AppViewModelFactory

/**
 * Full-screen feedback prompt drawn over the whole signed-in UI (`OscarNavHost`). Back is
 * consumed and there is no close button: it goes away on an answer or at `respondUntil`.
 */
@Composable
fun AlarmResponseOverlay(
    permissions: List<String>,
    viewModel: AlarmResponseOverlayViewModel = viewModel(factory = AppViewModelFactory),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val round = state.round ?: return
    BackHandler(enabled = true) { }
    AlarmResponseOverlayContent(round = round, state = state, onRespond = { viewModel.respond(it, permissions) })
}

@Composable
private fun AlarmResponseOverlayContent(
    round: PendingAlarmResponse,
    state: AlarmResponseOverlayUiState,
    onRespond: (String) -> Unit,
) {
    val now by rememberNowMs()
    // A Surface swallows touches, so nothing underneath can be reached while it is shown.
    Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(
            modifier =
                Modifier
                    .fillMaxSize()
                    .windowInsetsPadding(WindowInsets.safeDrawing)
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 24.dp, vertical = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                "Rückmeldung",
                style = MaterialTheme.typography.labelLarge,
                fontWeight = FontWeight.SemiBold,
                color = MaterialTheme.colorScheme.error,
            )
            Text(
                round.keyword?.trim()?.ifEmpty { null } ?: "Einsatz",
                fontSize = 28.sp,
                lineHeight = 34.sp,
                fontWeight = FontWeight.Bold,
            )
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text("Einsatznummer ${round.incidentNumber}", style = MaterialTheme.typography.bodyMedium)
                round.unitName?.trim()?.ifEmpty { null }?.let { unitName ->
                    Text(unitName, style = MaterialTheme.typography.bodyMedium)
                }
                Text(
                    round.alarmDatetime?.let { Formatters.formatDateTime(it) } ?: "Zeitpunkt unbekannt",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Text(
                "Noch " +
                    AlarmResponseRounds.formatCountdown(AlarmResponseRounds.secondsLeft(round.respondUntil, now)) +
                    " · bis ${Formatters.formatTime(round.respondUntil)}",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.padding(bottom = 12.dp),
            )
            AlarmResponseAnswer.ALL.forEach { answer ->
                OverlayAnswerButton(
                    answer = answer,
                    enabled = state.buttonsEnabled,
                    loading = state.submitting == answer,
                    onClick = onRespond,
                )
            }
            state.error?.let { error ->
                Text(
                    error,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.error,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
        }
    }
}

@Composable
private fun OverlayAnswerButton(
    answer: String,
    enabled: Boolean,
    loading: Boolean,
    onClick: (String) -> Unit,
) {
    val color = alarmResponseAnswerColor(answer)
    Button(
        onClick = { onClick(answer) },
        enabled = enabled,
        modifier = Modifier.fillMaxWidth().height(72.dp),
        shape = RoundedCornerShape(14.dp),
        colors =
            ButtonDefaults.buttonColors(
                containerColor = color,
                contentColor = Color.White,
                disabledContainerColor = color.copy(alpha = 0.5f),
                disabledContentColor = Color.White,
            ),
    ) {
        if (loading) {
            CircularProgressIndicator(color = Color.White, strokeWidth = 2.dp, modifier = Modifier.size(24.dp))
        } else {
            Text(AlarmResponseAnswer.buttonLabel(answer), fontSize = 20.sp, fontWeight = FontWeight.Bold)
        }
    }
}
