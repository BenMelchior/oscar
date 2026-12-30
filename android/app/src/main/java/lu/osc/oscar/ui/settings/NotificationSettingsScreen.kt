package lu.osc.oscar.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState

private const val SUBSCRIBE_INTERVENTIONS_PERMISSION = "alarms:subscribe_interventions"

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NotificationSettingsScreen(
    user: User,
    onBack: () -> Unit,
    viewModel: NotificationSettingsViewModel = viewModel(factory = AppViewModelFactory),
) {
    val canSubscribe = SUBSCRIBE_INTERVENTIONS_PERMISSION in user.permissions
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(canSubscribe) { if (canSubscribe) viewModel.start() }

    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(state.message) {
        val message = state.message ?: return@LaunchedEffect
        snackbar.showSnackbar(message)
        viewModel.consumeMessage()
    }

    Scaffold(
        containerColor = Color.Transparent,
        snackbarHost = { SnackbarHost(snackbar) },
        topBar = {
            TopAppBar(
                title = { Text("Benachrichtigungen") },
                navigationIcon = {
                    IconButton(
                        onClick = onBack,
                    ) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Profil") }
                },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = Color.Transparent),
            )
        },
    ) { padding ->
        if (!canSubscribe) {
            Box(Modifier.fillMaxSize().padding(padding).padding(24.dp), contentAlignment = Alignment.Center) {
                Text(
                    "Du hast keine Berechtigung, Einsatzbenachrichtigungen zu konfigurieren.",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            return@Scaffold
        }
        PullToRefreshBox(
            isRefreshing = state.isRefreshing,
            onRefresh = viewModel::refresh,
            modifier = Modifier.fillMaxSize().padding(padding),
        ) {
            when (val settings = state.settings) {
                Loadable.Loading -> {
                    LoadingState(modifier = Modifier.fillMaxSize())
                }

                is Loadable.Error -> {
                    ErrorState(settings.message, onRetry = viewModel::retry, modifier = Modifier.fillMaxSize())
                }

                is Loadable.Success -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        item {
                            Column(
                                Modifier.padding(horizontal = 4.dp),
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Text(
                                    "Benachrichtigungen",
                                    style = MaterialTheme.typography.titleLarge,
                                    fontWeight = FontWeight.Bold,
                                )
                                val entity = settings.data.primaryEntityName?.let { " ($it)" } ?: ""
                                Text(
                                    "Wähle pro Dienstplan, wie du über neue Einsätze informiert werden möchtest$entity.",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                        if (state.subscriptions.isEmpty()) {
                            item {
                                GroupedSection {
                                    Text(
                                        "Für die primäre Einheit sind noch keine Dienstpläne vorhanden.",
                                        style = MaterialTheme.typography.bodyLarge,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        modifier = Modifier.padding(12.dp),
                                    )
                                }
                            }
                        }
                        state.subscriptions.forEach { unit ->
                            item(key = unit.unitId) {
                                GroupedSection(title = unit.unitName) {
                                    Column {
                                        SwitchRow(
                                            "Push (Mobile App)",
                                            unit.pushEnabled,
                                        ) { viewModel.setPush(unit.unitId, it) }
                                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                        SwitchRow(
                                            "Frontend (Live-Benachrichtigung)",
                                            unit.frontendEnabled,
                                        ) { viewModel.setFrontend(unit.unitId, it) }
                                    }
                                }
                            }
                        }
                        if (state.subscriptions.isNotEmpty()) {
                            item {
                                Button(
                                    onClick = viewModel::save,
                                    enabled = state.dirty && !state.isSaving,
                                    modifier = Modifier.fillMaxWidth(),
                                ) { Text(if (state.isSaving) "Speichere…" else "Speichern") }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SwitchRow(
    label: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
        Switch(checked = checked, onCheckedChange = onChange)
    }
}
