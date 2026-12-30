package lu.osc.oscar.ui.activities

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.model.ActivityDetail
import lu.osc.oscar.data.model.ParticipantState
import lu.osc.oscar.data.model.SurveyState
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState
import lu.osc.oscar.ui.components.OscarCard
import lu.osc.oscar.ui.components.SectionHeader

/** Colour of a participant state: green / orange / red, grey for no answer. */
fun participantStateColor(state: String?): Color =
    when (state) {
        ParticipantState.PRESENT -> Color(0xFF16A34A)
        ParticipantState.EXCUSED -> Color(0xFFEA580C)
        ParticipantState.ABSENT -> Color(0xFFDC2626)
        else -> Color.Gray
    }

/** Survey screen reached from the dashboard widget, a push or `oscar://activities/{id}`. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ActivitySurveyScreen(
    activityId: String,
    user: User,
    onBack: () -> Unit,
    viewModel: ActivitySurveyViewModel = viewModel(factory = AppViewModelFactory),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(activityId) { viewModel.start(activityId) }

    Scaffold(
        containerColor = Color.Transparent,
        topBar = {
            TopAppBar(
                title = { Text("Umfrage") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Zurück")
                    }
                },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = Color.Transparent),
            )
        },
    ) { padding ->
        PullToRefreshBox(
            isRefreshing = state.isRefreshing,
            onRefresh = viewModel::refresh,
            modifier = Modifier.fillMaxSize().padding(padding),
        ) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                when (val detail = state.detail) {
                    Loadable.Loading -> {
                        item { LoadingState() }
                    }

                    is Loadable.Error -> {
                        item { ErrorState(detail.message, onRetry = viewModel::retry) }
                    }

                    is Loadable.Success -> {
                        item { InfoCard(detail.data) }
                        item {
                            AnswerCard(
                                detail = detail.data,
                                isPending = state.isPending,
                                error = state.error,
                                onRespond = viewModel::respond,
                            )
                        }
                    }
                }
            }
        }
    }
    // `user` is part of the route contract so the screen can gate on permissions later.
    @Suppress("UNUSED_EXPRESSION")
    user
}

@Composable
private fun InfoCard(detail: ActivityDetail) {
    OscarCard {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(detail.label, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            Text(
                detail.groupName,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                "${Formatters.formatWeekdayDateTime(detail.startAt)} – ${Formatters.formatTime(detail.endAt)}",
                style = MaterialTheme.typography.bodyMedium,
            )
            val description = detail.description?.trim().orEmpty()
            if (description.isNotEmpty()) {
                Text(description, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(top = 4.dp))
            }
        }
    }
}

@Composable
private fun AnswerCard(
    detail: ActivityDetail,
    isPending: Boolean,
    error: String?,
    onRespond: (String) -> Unit,
) {
    OscarCard {
        SectionHeader("Meine Antwort")
        Text(
            ParticipantState.label(detail.myState),
            style = MaterialTheme.typography.bodyLarge,
            fontWeight = FontWeight.SemiBold,
            color = participantStateColor(detail.myState),
        )
        when {
            !detail.isMember -> {
                Text(
                    "Du bist kein Mitglied dieser Gruppe.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = 8.dp),
                )
            }

            detail.isSurveyOpen -> {
                detail.surveyClosesAt?.let { closesAt ->
                    Text(
                        "Antwort möglich bis ${Formatters.formatWeekdayDateTime(closesAt)}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(top = 4.dp),
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    AnswerButton(
                        label = "Anmelden",
                        answer = ParticipantState.PRESENT,
                        selected = detail.myState == ParticipantState.PRESENT,
                        enabled = !isPending,
                        onClick = onRespond,
                        modifier = Modifier.weight(1f),
                    )
                    AnswerButton(
                        label = "Abmelden",
                        answer = ParticipantState.EXCUSED,
                        selected = detail.myState == ParticipantState.EXCUSED,
                        enabled = !isPending,
                        onClick = onRespond,
                        modifier = Modifier.weight(1f),
                    )
                }
            }

            else -> {
                Text(
                    closedMessage(detail),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = 8.dp),
                )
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

fun closedMessage(detail: ActivityDetail): String =
    when {
        detail.closedAt != null -> "Aktivität abgeschlossen"
        detail.surveyState == SurveyState.NOT_STARTED -> "Die Umfrage wurde noch nicht gestartet."
        else -> "Umfrage beendet"
    }

@Composable
fun AnswerButton(
    label: String,
    answer: String,
    selected: Boolean,
    enabled: Boolean,
    onClick: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Button(
        onClick = { onClick(answer) },
        enabled = enabled,
        modifier = modifier,
        colors =
            ButtonDefaults.buttonColors(
                containerColor =
                    if (selected) {
                        participantStateColor(
                            answer,
                        )
                    } else {
                        MaterialTheme.colorScheme.secondaryContainer
                    },
                contentColor = if (selected) Color.White else MaterialTheme.colorScheme.onSecondaryContainer,
            ),
    ) {
        Text(label)
    }
}
