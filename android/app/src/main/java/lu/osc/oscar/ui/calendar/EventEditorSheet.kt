package lu.osc.oscar.ui.calendar

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Repeat
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.CalendarListItem
import lu.osc.oscar.data.model.EditScope
import lu.osc.oscar.domain.EventForm
import lu.osc.oscar.domain.EventFormState
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.domain.Recurrence
import lu.osc.oscar.ui.components.CalendarIcon
import lu.osc.oscar.ui.components.calendarColor
import lu.osc.oscar.ui.theme.LocalOscarColors
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneOffset

/** `EventDialog.tsx` as a bottom sheet: create / edit / read-only, recurrence, scope and delete prompts. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EventEditorSheet(
    editor: EditorState,
    writableCalendars: List<CalendarListItem>,
    onDismiss: () -> Unit,
    onFormChange: ((EventFormState) -> EventFormState) -> Unit,
    onToggleAllDay: (Boolean) -> Unit,
    onSelectCalendar: (String) -> Unit,
    onSave: () -> Unit,
    onDelete: () -> Unit,
    onChooseScope: (EditScope) -> Unit,
    onConfirmDelete: () -> Unit,
    onCancelPrompt: () -> Unit,
) {
    val form = editor.form
    val readOnly = editor.readOnly
    val title =
        when {
            readOnly -> "Termin"
            editor.isEdit -> "Termin bearbeiten"
            else -> "Termin erstellen"
        }

    ModalBottomSheet(onDismissRequest = onDismiss, containerColor = MaterialTheme.colorScheme.background) {
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(
                    rememberScrollState(),
                ).padding(horizontal = 16.dp)
                .padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(title, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)

            val calendar = editor.calendar
            if (readOnly && calendar != null) {
                val color = calendarColor(calendar.color)
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Box(
                        Modifier
                            .size(
                                24.dp,
                            ).background(
                                color.copy(alpha = 0.15f),
                                RoundedCornerShape(4.dp),
                            ).border(1.dp, color, RoundedCornerShape(4.dp)),
                        contentAlignment = Alignment.Center,
                    ) { CalendarIcon(icon = calendar.icon, color = color, size = 14) }
                    Text(
                        calendar.name + if (calendar.isIcal) " · externer Kalender, nur lesbar" else " · nur lesbar",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }

            if (!readOnly) {
                DropdownField(
                    label = "Kalender *",
                    value = writableCalendars.firstOrNull { it.id == form.calendarId }?.name ?: "",
                    options = writableCalendars.map { it.name },
                    enabled = !editor.isEdit,
                    onSelect = { index -> onSelectCalendar(writableCalendars[index].id) },
                )
            }

            OutlinedTextField(
                value = form.summary,
                onValueChange = { value -> onFormChange { it.copy(summary = value.take(EventFormState.SUMMARY_MAX)) } },
                label = { Text("Titel *") },
                enabled = !readOnly,
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )

            Row(
                Modifier
                    .fillMaxWidth()
                    .border(
                        1.dp,
                        LocalOscarColors.current.border,
                        RoundedCornerShape(8.dp),
                    ).padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Ganztägig", style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
                Switch(checked = form.allDay, onCheckedChange = onToggleAllDay, enabled = !readOnly)
            }

            Text(
                if (form.allDay) "Von" else "Beginn *",
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                DateField(
                    label = null,
                    value = form.startDate,
                    enabled = !readOnly,
                    modifier = Modifier.weight(1f),
                ) { day ->
                    onFormChange {
                        it.copy(startDate = day)
                    }
                }
                if (!form.allDay) {
                    TimeField(
                        value = form.startTime,
                        enabled = !readOnly,
                        modifier = Modifier.weight(0.7f),
                    ) { time ->
                        onFormChange {
                            it.copy(startTime = time)
                        }
                    }
                }
            }
            Text(
                if (form.allDay) "Bis (einschließlich)" else "Ende *",
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                DateField(
                    label = null,
                    value = form.endDate,
                    enabled = !readOnly,
                    modifier = Modifier.weight(1f),
                ) { day ->
                    onFormChange {
                        it.copy(endDate = day)
                    }
                }
                if (!form.allDay) {
                    TimeField(
                        value = form.endTime,
                        enabled = !readOnly,
                        modifier = Modifier.weight(0.7f),
                    ) { time ->
                        onFormChange {
                            it.copy(endTime = time)
                        }
                    }
                }
            }

            val event = editor.event
            if (readOnly) {
                val rule = event?.rrule
                if (event?.isRecurring == true && rule != null) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Icon(
                            Icons.Filled.Repeat,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(12.dp),
                        )
                        Text(
                            Recurrence.describe(rule, EventForm.startDateTime(form).toLocalDate()),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            } else if (editor.isEdit && event?.isRecurring == true && event.rrule == null) {
                Text(
                    "Die Wiederholungsregel dieser Serie kann hier nicht bearbeitet werden.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            } else {
                RecurrenceFields(form = form, enabled = !readOnly, onChange = onFormChange)
            }

            OutlinedTextField(
                value = form.location,
                onValueChange = { value ->
                    onFormChange { it.copy(location = value.take(EventFormState.LOCATION_MAX)) }
                },
                label = { Text("Ort") },
                enabled = !readOnly,
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = form.description,
                onValueChange = { value ->
                    onFormChange { it.copy(description = value.take(EventFormState.DESCRIPTION_MAX)) }
                },
                label = { Text("Beschreibung") },
                enabled = !readOnly,
                minLines = 3,
                modifier = Modifier.fillMaxWidth(),
            )

            editor.error?.let {
                Text(
                    it,
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }

            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (editor.isEdit && !readOnly) {
                    TextButton(onClick = onDelete, enabled = !editor.isSaving) {
                        Icon(
                            Icons.Outlined.Delete,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.error,
                            modifier = Modifier.size(18.dp),
                        )
                        Spacer(Modifier.size(6.dp))
                        Text("Löschen", color = MaterialTheme.colorScheme.error)
                    }
                }
                Spacer(Modifier.weight(1f))
                OutlinedButton(onClick = onDismiss) { Text(if (readOnly) "Schließen" else "Abbrechen") }
                if (!readOnly) {
                    Button(onClick = onSave, enabled = !editor.isSaving) {
                        if (editor.isSaving) {
                            CircularProgressIndicator(
                                Modifier.size(16.dp),
                                strokeWidth = 2.dp,
                                color = MaterialTheme.colorScheme.onPrimary,
                            )
                            Spacer(Modifier.size(8.dp))
                        }
                        Text("Speichern")
                    }
                }
            }
        }
    }

    editor.scopePrompt?.let { action ->
        RecurringScopeDialog(action = action, onChoose = onChooseScope, onCancel = onCancelPrompt)
    }
    if (editor.confirmDelete) {
        AlertDialog(
            onDismissRequest = onCancelPrompt,
            title = { Text("Termin „${editor.event?.summary.orEmpty()}\" löschen?") },
            confirmButton = {
                TextButton(
                    onClick = onConfirmDelete,
                ) { Text("Löschen", color = MaterialTheme.colorScheme.error) }
            },
            dismissButton = { TextButton(onClick = onCancelPrompt) { Text("Abbrechen") } },
        )
    }
}

/** A read-only text field that opens a menu — the phone replacement for `<select>`. */
@Composable
fun DropdownField(
    label: String,
    value: String,
    options: List<String>,
    enabled: Boolean,
    onSelect: (Int) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    Box(Modifier.fillMaxWidth()) {
        OutlinedButton(
            onClick = { open = true },
            enabled = enabled,
            shape = RoundedCornerShape(8.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(Modifier.weight(1f)) {
                Text(
                    label,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    value.ifEmpty { "—" },
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurface,
                )
            }
            Icon(Icons.Filled.ArrowDropDown, contentDescription = null)
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            options.forEachIndexed { index, option ->
                DropdownMenuItem(
                    text = { Text(option) },
                    onClick = {
                        open = false
                        onSelect(index)
                    },
                )
            }
        }
    }
}

/** Date button opening a Material `DatePickerDialog`; the picker works in UTC epoch days. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DateField(
    label: String?,
    value: LocalDate,
    enabled: Boolean,
    modifier: Modifier = Modifier,
    onChange: (LocalDate) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    Column(modifier) {
        if (label != null) {
            Text(
                label,
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(bottom = 4.dp),
            )
        }
        OutlinedButton(onClick = {
            open = true
        }, enabled = enabled, shape = RoundedCornerShape(8.dp), modifier = Modifier.fillMaxWidth()) {
            Text(Formatters.formatDate(value), color = MaterialTheme.colorScheme.onSurface)
        }
    }
    if (open) {
        val pickerState =
            rememberDatePickerState(
                initialSelectedDateMillis = value.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli(),
            )
        DatePickerDialog(
            onDismissRequest = { open = false },
            confirmButton = {
                TextButton(
                    onClick = {
                        pickerState.selectedDateMillis?.let { millis ->
                            onChange(Instant.ofEpochMilli(millis).atZone(ZoneOffset.UTC).toLocalDate())
                        }
                        open = false
                    },
                ) { Text("OK") }
            },
            dismissButton = { TextButton(onClick = { open = false }) { Text("Abbrechen") } },
        ) { DatePicker(state = pickerState) }
    }
}

/** Time button opening a 24 h `TimePicker` in a dialog. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TimeField(
    value: LocalTime,
    enabled: Boolean,
    modifier: Modifier = Modifier,
    onChange: (LocalTime) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    OutlinedButton(
        onClick = { open = true },
        enabled = enabled,
        shape = RoundedCornerShape(8.dp),
        modifier = modifier,
    ) {
        Text("%02d:%02d".format(value.hour, value.minute), color = MaterialTheme.colorScheme.onSurface)
    }
    if (open) {
        val pickerState =
            rememberTimePickerState(initialHour = value.hour, initialMinute = value.minute, is24Hour = true)
        AlertDialog(
            onDismissRequest = { open = false },
            confirmButton = {
                TextButton(
                    onClick = {
                        onChange(LocalTime.of(pickerState.hour, pickerState.minute))
                        open = false
                    },
                ) { Text("OK") }
            },
            dismissButton = { TextButton(onClick = { open = false }) { Text("Abbrechen") } },
            text = { TimePicker(state = pickerState) },
        )
    }
}
