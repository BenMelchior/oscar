package lu.osc.oscar.ui.alarmresponse

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import lu.osc.oscar.data.model.AlarmResponseAnswer
import lu.osc.oscar.data.model.AlarmResponseCounts
import lu.osc.oscar.domain.AlarmResponseRounds

/** Colour of an answer: green / orange / red, grey for no answer. */
fun alarmResponseAnswerColor(answer: String?): Color =
    when (answer) {
        AlarmResponseAnswer.COMING -> Color(0xFF16A34A)
        AlarmResponseAnswer.COMING_LATER -> Color(0xFFEA580C)
        AlarmResponseAnswer.NOT_COMING -> Color(0xFFDC2626)
        else -> Color.Gray
    }

/**
 * `ResponseCountBoxes.tsx`: green "Kommen", orange "Kommen später", red "Kommen nicht", and with
 * [showRate] the progress bar "{answered} / {eligible} Rückmeldungen · {pct} %".
 */
@Composable
fun ResponseCountBoxes(
    counts: AlarmResponseCounts,
    modifier: Modifier = Modifier,
    showRate: Boolean = false,
) {
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            CountBox("Kommen", counts.coming, AlarmResponseAnswer.COMING, Modifier.weight(1f))
            CountBox("Kommen später", counts.comingLater, AlarmResponseAnswer.COMING_LATER, Modifier.weight(1f))
            CountBox("Kommen nicht", counts.notComing, AlarmResponseAnswer.NOT_COMING, Modifier.weight(1f))
        }
        if (showRate) {
            val rate = AlarmResponseRounds.responseRate(counts)
            LinearProgressIndicator(
                progress = { rate.fraction },
                modifier = Modifier.fillMaxWidth(),
            )
            Text(
                rate.label,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun CountBox(
    label: String,
    count: Int,
    answer: String,
    modifier: Modifier = Modifier,
) {
    val color = alarmResponseAnswerColor(answer)
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(10.dp),
        color = color.copy(alpha = 0.12f),
        border = BorderStroke(1.dp, color.copy(alpha = 0.4f)),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 6.dp, vertical = 10.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                count.toString(),
                style = MaterialTheme.typography.headlineSmall,
                fontWeight = FontWeight.Bold,
                color = color,
            )
            Text(
                label,
                style = MaterialTheme.typography.labelSmall,
                color = color,
                textAlign = TextAlign.Center,
            )
        }
    }
}

/** Wall-clock millis, re-read every [intervalMs]: drives countdowns and hides rounds at `respondUntil`. */
@Composable
fun rememberNowMs(intervalMs: Long = 1_000L): State<Long> =
    produceState(System.currentTimeMillis(), intervalMs) {
        while (true) {
            value = System.currentTimeMillis()
            delay(intervalMs)
        }
    }
