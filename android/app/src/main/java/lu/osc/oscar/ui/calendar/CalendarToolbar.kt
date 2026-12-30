package lu.osc.oscar.ui.calendar

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ChevronLeft
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.outlined.FilterList
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import lu.osc.oscar.domain.CalendarView

/** `CalendarToolbar.tsx`: prev / next / Heute, range title, Woche | Monat, filter and "+" (writers only). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CalendarToolbar(
    title: String,
    view: CalendarView,
    canCreate: Boolean,
    onViewChange: (CalendarView) -> Unit,
    onPrevious: () -> Unit,
    onNext: () -> Unit,
    onToday: () -> Unit,
    onFilter: () -> Unit,
    onCreate: () -> Unit,
) {
    Column(
        Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = onPrevious) { Icon(Icons.Filled.ChevronLeft, contentDescription = "Zurück") }
            IconButton(onClick = onNext) { Icon(Icons.Filled.ChevronRight, contentDescription = "Weiter") }
            TextButton(onClick = onToday) { Text("Heute") }
            Text(
                title,
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f).padding(start = 4.dp),
                maxLines = 1,
            )
            IconButton(onClick = onFilter) { Icon(Icons.Outlined.FilterList, contentDescription = "Kalender") }
            if (canCreate) {
                IconButton(onClick = onCreate) { Icon(Icons.Filled.Add, contentDescription = "Termin erstellen") }
            }
        }
        SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(horizontal = 8.dp)) {
            val options = listOf(CalendarView.WEEK to "Woche", CalendarView.MONTH to "Monat")
            options.forEachIndexed { index, (option, label) ->
                SegmentedButton(
                    selected = view == option,
                    onClick = { onViewChange(option) },
                    shape = SegmentedButtonDefaults.itemShape(index = index, count = options.size),
                ) { Text(label) }
            }
        }
    }
}
