package lu.osc.oscar.ui.interventions

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.outlined.Place
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.TileAccess
import lu.osc.oscar.data.model.AlarmResponder
import lu.osc.oscar.data.model.AlarmResponseAnswer
import lu.osc.oscar.data.model.AlarmResponseContext
import lu.osc.oscar.data.model.AlarmResponsesSummary
import lu.osc.oscar.data.model.InterventionDetail
import lu.osc.oscar.data.model.RespondentRole
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.Coordinates
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.domain.InterventionMaps
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.alarmresponse.ResponseCountBoxes
import lu.osc.oscar.ui.alarmresponse.alarmResponseAnswerColor
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState
import lu.osc.oscar.ui.components.OscarCard
import lu.osc.oscar.ui.components.SectionHeader
import lu.osc.oscar.ui.components.ShiftAssignmentsList
import lu.osc.oscar.ui.components.StatusBadge

/** Address lines of `InterventionDetailScreen.tsx` (`formatAddress`). */
fun formatAddress(detail: InterventionDetail): String? {
    val line1 =
        listOfNotNull(detail.targetStreet?.trim(), detail.targetLocality?.trim())
            .filter {
                it.isNotEmpty()
            }.joinToString(", ")
    val line2 =
        listOfNotNull(detail.targetMunicipality?.trim(), detail.targetRegion?.trim())
            .filter {
                it.isNotEmpty()
            }.joinToString(", ")
    val parts = listOf(line1, line2).filter { it.isNotEmpty() }
    return if (parts.isEmpty()) null else parts.joinToString("\n")
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun InterventionDetailScreen(
    alarmId: String,
    user: User,
    onBack: () -> Unit,
    onOpenExternalMap: (String) -> Unit,
    viewModel: InterventionDetailViewModel = viewModel(factory = AppViewModelFactory),
    responseViewModel: AlarmResponseViewModel = viewModel(factory = AppViewModelFactory),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val feedback by responseViewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(alarmId) {
        viewModel.start(alarmId)
        responseViewModel.start(alarmId)
    }

    Scaffold(
        containerColor = Color.Transparent,
        topBar = {
            TopAppBar(
                title = { Text("Einsatz") },
                navigationIcon = {
                    IconButton(
                        onClick = onBack,
                    ) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Zurück") }
                },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = Color.Transparent),
            )
        },
    ) { padding ->
        PullToRefreshBox(
            isRefreshing = state.isRefreshing,
            onRefresh = {
                viewModel.refresh()
                responseViewModel.refresh()
            },
            modifier = Modifier.fillMaxSize().padding(padding),
        ) {
            when (val detail = state.detail) {
                Loadable.Loading -> {
                    LoadingState(modifier = Modifier.fillMaxSize())
                }

                is Loadable.Error -> {
                    // A 403 reads "Kein Zugriff auf diesen Einsatz" (no view_details, no "coming" answer).
                    ErrorState(
                        detail.message,
                        onRetry = {
                            viewModel.retry()
                            responseViewModel.refresh()
                        },
                        modifier = Modifier.fillMaxSize(),
                    )
                }

                is Loadable.Success -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        val data = detail.data
                        item(key = "alert") { AlertCard(data) }
                        data.description?.trim()?.takeIf { it.isNotEmpty() }?.let { description ->
                            item(key = "description") {
                                OscarCard {
                                    SectionHeader("Beschreibung")
                                    Text(description, style = MaterialTheme.typography.bodyLarge)
                                }
                            }
                        }
                        item(
                            key = "map",
                        ) {
                            MapCard(
                                coordinates = state.coordinates,
                                tiles = state.tileAccess,
                                detailsExpired = data.detailsExpired,
                                onOpenExternalMap = onOpenExternalMap,
                            )
                        }
                        data.shownCalledShifts.forEach { called ->
                            val shift = called.shift
                            item(key = "shift-${shift.id}") {
                                OscarCard {
                                    SectionHeader("Alarmierte Schicht")
                                    if (called.unitName.isNotEmpty()) {
                                        Text(
                                            called.unitName,
                                            style = MaterialTheme.typography.titleMedium,
                                            modifier = Modifier.padding(bottom = 4.dp),
                                        )
                                    }
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                        modifier = Modifier.padding(bottom = 8.dp),
                                    ) {
                                        StatusBadge(shift.status)
                                        Text(
                                            "${Formatters.formatTime(
                                                shift.startAt,
                                            )} – ${Formatters.formatTime(shift.endAt)}",
                                            style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        )
                                    }
                                    ShiftAssignmentsList(
                                        assignments = shift.assignments,
                                        currentUserHandle = user.handle,
                                    )
                                }
                            }
                        }
                        // Only alarms that had a feedback round, open or closed. Whoever can open
                        // this page may read the summary too (same backend rule).
                        when (val summary = feedback.summary) {
                            is Loadable.Success -> {
                                if (summary.data.hasRound) {
                                    item(key = "responses") {
                                        ResponsesCard(summary.data, myResponse = feedback.myResponse)
                                    }
                                }
                            }

                            is Loadable.Error -> {
                                item(key = "responses") {
                                    OscarCard {
                                        SectionHeader("Rückmeldungen")
                                        Text(
                                            summary.message,
                                            style = MaterialTheme.typography.bodyMedium,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        )
                                    }
                                }
                            }

                            Loadable.Loading -> {
                                Unit
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun AlertCard(data: InterventionDetail) {
    val error = MaterialTheme.colorScheme.error
    OscarCard(containerColor = error, border = BorderStroke(1.dp, error)) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                data.keyword?.trim()?.ifEmpty { null } ?: "Einsatz",
                fontSize = 24.sp,
                lineHeight = 30.sp,
                fontWeight = FontWeight.Bold,
                color = Color.White,
            )
            formatAddress(
                data,
            )?.let { Text(it, fontSize = 16.sp, lineHeight = 22.sp, color = Color.White.copy(alpha = 0.92f)) }
            Text(
                (data.alarmDatetime?.let { Formatters.formatDateTime(it) } ?: "Zeitpunkt unbekannt") +
                    (data.resourceCalled?.let { " · $it" } ?: ""),
                style = MaterialTheme.typography.bodySmall,
                color = Color.White.copy(alpha = 0.8f),
            )
            Text(
                "Einsatznummer ${data.incidentNumber}",
                style = MaterialTheme.typography.bodySmall,
                color = Color.White.copy(alpha = 0.8f),
            )
        }
    }
}

/** Count boxes with the rate, who answered what, and the own answer — read-only. */
@Composable
private fun ResponsesCard(
    summary: AlarmResponsesSummary,
    myResponse: AlarmResponseContext?,
) {
    OscarCard {
        SectionHeader("Rückmeldungen")
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            ResponseCountBoxes(counts = summary.counts, showRate = true)
            summary.backupRequestedAt?.let { requestedAt ->
                Text(
                    "Verstärkung angefordert: ${summary.backupGroupName ?: "Alarmgruppe"} um " +
                        Formatters.formatTime(requestedAt),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
            Text(
                if (summary.isOpen) "Offen bis ${Formatters.formatTime(summary.respondUntil)}" else "Frist abgelaufen",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            ResponderList(title = "Kommen", responders = summary.coming)
            ResponderList(title = "Kommen später", responders = summary.comingLater)
            ResponderList(title = "Kommen nicht", responders = summary.notComing)
            myResponse?.let { OwnAnswer(it, isOpen = summary.isOpen) }
        }
    }
}

/** The caller's answer as a coloured label; changing it is only possible from the dashboard. */
@Composable
private fun OwnAnswer(
    context: AlarmResponseContext,
    isOpen: Boolean,
) {
    Text(
        "Meine Rückmeldung",
        style = MaterialTheme.typography.labelLarge,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier.padding(top = 12.dp),
    )
    Text(
        AlarmResponseAnswer.label(context.myAnswer),
        style = MaterialTheme.typography.bodyLarge,
        fontWeight = FontWeight.SemiBold,
        color = alarmResponseAnswerColor(context.myAnswer),
    )
    if (isOpen) {
        Text(
            "Ändern über das Dashboard, solange die Rückmeldung offen ist",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun ResponderList(
    title: String,
    responders: List<AlarmResponder>,
) {
    Text(
        title,
        style = MaterialTheme.typography.labelLarge,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier.padding(top = 8.dp),
    )
    if (responders.isEmpty()) {
        Text("–", style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        responders.forEach { responder ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(responder.displayName, style = MaterialTheme.typography.bodyMedium)
                    Text(
                        "${responder.handle} · ${RespondentRole.label(responder.role)}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                responder.respondedAt?.let { respondedAt ->
                    Text(
                        Formatters.formatTime(respondedAt),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

@Composable
private fun MapCard(
    coordinates: Loadable<Coordinates?>,
    tiles: TileAccess?,
    detailsExpired: Boolean,
    onOpenExternalMap: (String) -> Unit,
) {
    OscarCard {
        when (coordinates) {
            Loadable.Loading -> {
                MapPlaceholder { LoadingState(message = "Karte wird geladen…") }
            }

            is Loadable.Error -> {
                MapPlaceholder { ErrorState(coordinates.message) }
            }

            is Loadable.Success -> {
                val coords = coordinates.data
                if (coords == null) {
                    MapPlaceholder {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Icon(
                                Icons.Outlined.Place,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Text(
                                if (detailsExpired) {
                                    "Standortdaten wurden nach Ablauf der Aufbewahrungsfrist gelöscht."
                                } else {
                                    "Keine Kartendaten für diesen Einsatzort verfügbar."
                                },
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                textAlign = TextAlign.Center,
                            )
                        }
                    }
                } else {
                    Row(
                        Modifier.fillMaxWidth().padding(bottom = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        SectionHeader("Einsatzort", modifier = Modifier.weight(1f))
                        OutlinedButton(
                            onClick = { onOpenExternalMap(InterventionMaps.externalMapUrl(coords.lat, coords.lon)) },
                        ) {
                            Text("In Karte öffnen")
                        }
                    }
                    if (tiles == null) {
                        MapPlaceholder { LoadingState(message = "Karte wird geladen…") }
                    } else {
                        InterventionMap(coordinates = coords, tiles = tiles)
                    }
                }
            }
        }
    }
}

@Composable
private fun MapPlaceholder(content: @Composable () -> Unit) {
    Box(
        Modifier
            .fillMaxWidth()
            .height(280.dp)
            .clip(RoundedCornerShape(12.dp))
            .padding(16.dp),
        contentAlignment = Alignment.Center,
    ) { content() }
}
