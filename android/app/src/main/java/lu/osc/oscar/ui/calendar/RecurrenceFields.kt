package lu.osc.oscar.ui.calendar

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Repeat
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.RecurrenceFreq
import lu.osc.oscar.domain.EndMode
import lu.osc.oscar.domain.EventForm
import lu.osc.oscar.domain.EventFormState
import lu.osc.oscar.domain.Recurrence
import lu.osc.oscar.ui.theme.LocalOscarColors
import java.time.LocalDate

/** `RecurrenceFields` of `EventDialog.tsx`: Wiederholung, Intervall, Wochentage, Endet, live preview. */
@Composable
fun RecurrenceFields(
    form: EventFormState,
    enabled: Boolean,
    onChange: ((EventFormState) -> EventFormState) -> Unit,
) {
    val start = EventForm.startDateTime(form).toLocalDate()
    val preview = EventForm.preview(form)

    Column(
        Modifier.fillMaxWidth().border(1.dp, LocalOscarColors.current.border, RoundedCornerShape(8.dp)).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        val repeatOptions: List<Pair<RecurrenceFreq?, String>> =
            listOf<Pair<RecurrenceFreq?, String>>(null to "Nie") +
                RecurrenceFreq.entries.map { it to Recurrence.FREQ_LABELS.getValue(it) }
        DropdownField(
            label = "Wiederholung",
            value = repeatOptions.first { it.first == form.repeat }.second,
            options = repeatOptions.map { it.second },
            enabled = enabled,
            onSelect = { index ->
                val repeat = repeatOptions[index].first
                onChange {
                    it.copy(
                        repeat = repeat,
                        weekdays =
                            if (repeat ==
                                RecurrenceFreq.WEEKLY
                            ) {
                                listOf(Recurrence.weekdayOf(start))
                            } else {
                                emptyList()
                            },
                    )
                }
            },
        )
        val repeat = form.repeat
        if (repeat != null) {
            val intervalLabel =
                when (repeat) {
                    RecurrenceFreq.DAILY -> "Alle … Tage"
                    RecurrenceFreq.WEEKLY -> "Alle … Wochen"
                    RecurrenceFreq.MONTHLY -> "Alle … Monate"
                    RecurrenceFreq.YEARLY -> "Alle … Jahre"
                }
            OutlinedTextField(
                value = form.interval,
                onValueChange = { value -> onChange { it.copy(interval = value.filter(Char::isDigit).take(2)) } },
                label = { Text(intervalLabel) },
                enabled = enabled,
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.fillMaxWidth(),
            )
            if (repeat == RecurrenceFreq.WEEKLY) {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        "Wochentage",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        Recurrence.WEEKDAYS.forEach { day ->
                            val active = day in form.weekdays
                            FilterChip(
                                selected = active,
                                enabled = enabled,
                                onClick = {
                                    onChange {
                                        it.copy(
                                            weekdays = if (active) it.weekdays - day else it.weekdays + day,
                                        )
                                    }
                                },
                                label = { Text(Recurrence.WEEKDAY_LABELS.getValue(day)) },
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
            }
            val endOptions = listOf(EndMode.NEVER to "Nie", EndMode.UNTIL to "Am", EndMode.COUNT to "Nach Anzahl")
            DropdownField(
                label = "Endet",
                value = endOptions.first { it.first == form.endMode }.second,
                options = endOptions.map { it.second },
                enabled = enabled,
                onSelect = { index -> onChange { it.copy(endMode = endOptions[index].first) } },
            )
            when (form.endMode) {
                EndMode.UNTIL -> {
                    DateField(
                        label = "Enddatum",
                        value = form.until ?: start,
                        enabled = enabled,
                        onChange = { day: LocalDate -> onChange { it.copy(until = day) } },
                    )
                }

                EndMode.COUNT -> {
                    OutlinedTextField(
                        value = form.count,
                        onValueChange = { value -> onChange { it.copy(count = value.filter(Char::isDigit).take(3)) } },
                        label = { Text("Anzahl Termine") },
                        enabled = enabled,
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                EndMode.NEVER -> {
                    Unit
                }
            }
        }
        if (preview != null) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Icon(
                    Icons.Filled.Repeat,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(12.dp),
                )
                Text(
                    preview,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}
