package lu.osc.oscar.ui.calendar

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import lu.osc.oscar.data.model.EditScope

/** `RecurringScopeDialog.tsx`: which occurrences of a series an edit or delete applies to. */
@Composable
fun RecurringScopeDialog(
    action: ScopeAction,
    onChoose: (EditScope) -> Unit,
    onCancel: () -> Unit,
) {
    val verb = if (action == ScopeAction.DELETE) "löschen" else "ändern"
    val participle = if (action == ScopeAction.DELETE) "gelöscht" else "geändert"
    AlertDialog(
        onDismissRequest = onCancel,
        title = { Text("Wiederholenden Termin $verb") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    "Welche Termine der Serie sollen $participle werden?",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                OutlinedButton(
                    onClick = { onChoose(EditScope.THIS) },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("Nur dieser Termin") }
                OutlinedButton(onClick = {
                    onChoose(EditScope.FOLLOWING)
                }, modifier = Modifier.fillMaxWidth()) { Text("Dieser und alle folgenden") }
                OutlinedButton(onClick = {
                    onChoose(EditScope.ALL)
                }, modifier = Modifier.fillMaxWidth()) { Text("Alle Termine der Serie") }
                if (action == ScopeAction.SAVE) {
                    Text(
                        "„Alle Termine\" setzt einzeln geänderte Termine der Serie zurück.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        },
        confirmButton = {},
        dismissButton = { TextButton(onClick = onCancel) { Text("Abbrechen") } },
    )
}
