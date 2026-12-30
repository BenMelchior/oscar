package lu.osc.oscar.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.AlarmPermissions
import lu.osc.oscar.domain.OverviewDashboard
import lu.osc.oscar.ui.AppViewModelFactory

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DashboardSettingsScreen(
    user: User,
    onUserUpdated: (User) -> Unit,
    onBack: () -> Unit,
    viewModel: DashboardSettingsViewModel = viewModel(factory = AppViewModelFactory),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { viewModel.syncUser(user) }
    LaunchedEffect(Unit) { viewModel.userUpdates.collect(onUserUpdated) }

    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(state.message) {
        val message = state.message ?: return@LaunchedEffect
        snackbar.showSnackbar(message)
        viewModel.consumeMessage()
    }

    val canReadCalendars = "calendars:read" in user.permissions
    val canReadAlarms = AlarmPermissions.canViewAlarms(user.permissions)

    Scaffold(
        containerColor = Color.Transparent,
        snackbarHost = { SnackbarHost(snackbar) },
        topBar = {
            TopAppBar(
                title = { Text("Übersicht") },
                navigationIcon = {
                    IconButton(
                        onClick = onBack,
                    ) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Profil") }
                },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = Color.Transparent),
            )
        },
    ) { padding ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(padding),
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            item {
                Column(Modifier.padding(horizontal = 4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("Übersicht", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
                    Text(
                        "Passe Module, Reihenfolge und Kalender auf der Startseite an.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            item {
                GroupedSection(
                    title = "Module anzeigen",
                    footer =
                        "Blende Bereiche auf der Übersicht ein oder aus. " +
                            "Kalender und Einsatzstatistik sind nur verfügbar, " +
                            "wenn du die entsprechenden Berechtigungen hast.",
                ) {
                    Column {
                        state.widgets.forEachIndexed { index, widget ->
                            Row(
                                Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    OverviewDashboard.WIDGET_LABELS[widget.id] ?: widget.id,
                                    style = MaterialTheme.typography.bodyLarge,
                                    modifier = Modifier.weight(1f),
                                )
                                Switch(
                                    checked = widget.visible,
                                    onCheckedChange = { viewModel.setVisible(widget.id, it) },
                                    enabled =
                                        !OverviewDashboard.isWidgetDisabled(
                                            widget.id,
                                            canReadCalendars,
                                            canReadAlarms,
                                        ),
                                )
                            }
                            if (widget.id == OverviewDashboard.ROSTERS) {
                                // Sits under the Dienstpläne switch: every row of that card starts open.
                                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                Row(
                                    Modifier.fillMaxWidth().padding(
                                        start = 32.dp,
                                        end = 16.dp,
                                        top = 6.dp,
                                        bottom = 6.dp,
                                    ),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        "Dienstpläne aufgeklappt starten",
                                        style = MaterialTheme.typography.bodyLarge,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Switch(
                                        checked = state.rostersExpanded,
                                        onCheckedChange = viewModel::setRostersExpanded,
                                        enabled = widget.visible && !state.isSavingRostersExpanded,
                                    )
                                }
                            }
                            if (index <
                                state.widgets.lastIndex
                            ) {
                                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                            }
                        }
                    }
                }
            }
            item {
                GroupedSection(
                    title = "Reihenfolge",
                    footer = "Verschiebe die Module mit den Pfeilen, um die Reihenfolge auf der Übersicht zu ändern.",
                ) {
                    DashboardWidgetOrderList(widgets = state.widgets, onMove = viewModel::move)
                }
            }
            if (canReadAlarms) {
                item {
                    GroupedSection(
                        title = "Letzte Einsätze",
                        footer =
                            "Zeigt Einsätze der letzten Stunden auf der Übersicht. Das Modul wird ausgeblendet, " +
                                "wenn kein Einsatz im gewählten Zeitraum vorliegt.",
                    ) {
                        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            NumberRow("Zeitraum in Stunden (1–48)", state.recentHours, "2", viewModel::setRecentHours)
                            Button(
                                onClick = viewModel::saveRecentHours,
                                enabled = state.recentHoursDirty && !state.isSavingHours,
                                modifier = Modifier.fillMaxWidth(),
                            ) { Text(if (state.isSavingHours) "Speichern…" else "Speichern") }
                        }
                    }
                }
            }
            if (canReadCalendars) {
                item {
                    GroupedSection(
                        title = "Kalender",
                        footer =
                            "Steuert den Kalender auf der Startseite. " +
                                "Es werden die vom Administrator hinterlegten Kalenderquellen angezeigt.",
                    ) {
                        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                                val modes = listOf("days" to "Nächste Tage", "events" to "Nächste Ereignisse")
                                modes.forEachIndexed { index, (mode, label) ->
                                    SegmentedButton(
                                        selected = state.calendarMode == mode,
                                        onClick = { viewModel.setCalendarMode(mode) },
                                        shape = SegmentedButtonDefaults.itemShape(index = index, count = modes.size),
                                    ) { Text(label, maxLines = 1) }
                                }
                            }
                            if (state.calendarMode == "days") {
                                NumberRow("Anzahl Tage (1–30)", state.calendarDays, "7", viewModel::setCalendarDays)
                            } else {
                                NumberRow(
                                    "Anzahl Ereignisse (1–100)",
                                    state.calendarEvents,
                                    "20",
                                    viewModel::setCalendarEvents,
                                )
                            }
                            Button(
                                onClick = viewModel::saveCalendar,
                                enabled = state.calendarDirty && !state.isSavingCalendar,
                                modifier = Modifier.fillMaxWidth(),
                            ) { Text(if (state.isSavingCalendar) "Speichern…" else "Speichern") }
                        }
                    }
                }
            }
            if (state.isSavingWidgets) {
                item {
                    Row(
                        Modifier.fillMaxWidth().padding(8.dp),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        CircularProgressIndicator(Modifier.width(20.dp))
                        Text(
                            "Speichere…",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(start = 8.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun NumberRow(
    label: String,
    value: String,
    placeholder: String,
    onChange: (String) -> Unit,
) {
    Row(
        Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(label, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
        OutlinedTextField(
            value = value,
            onValueChange = onChange,
            placeholder = { Text(placeholder, textAlign = TextAlign.End, modifier = Modifier.fillMaxWidth()) },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.width(96.dp),
        )
    }
}
