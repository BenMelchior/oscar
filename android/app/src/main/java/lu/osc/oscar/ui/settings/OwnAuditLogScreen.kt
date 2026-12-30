package lu.osc.oscar.ui.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.model.OwnAuditLogEntry
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState

/** What the server recorded about the signed-in member's account: when, what, from which IP. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OwnAuditLogScreen(
    onBack: () -> Unit,
    viewModel: OwnAuditLogViewModel = viewModel(factory = AppViewModelFactory),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { viewModel.start() }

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
                title = { Text("Aktivitätsprotokoll") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Einstellungen")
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
            val error = state.error
            when {
                state.isLoading -> LoadingState(modifier = Modifier.fillMaxSize())
                error != null -> ErrorState(error, onRetry = viewModel::retry, modifier = Modifier.fillMaxSize())
                else -> AuditLogList(state, onLoadMore = viewModel::loadMore)
            }
        }
    }
}

@Composable
private fun AuditLogList(
    state: OwnAuditLogUiState,
    onLoadMore: () -> Unit,
) {
    LazyColumn(Modifier.fillMaxSize()) {
        item {
            Text(
                "Sicherheitsrelevante Vorgänge zu deinem Konto, z. B. Anmeldungen, Änderungen und Datenexport.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(16.dp),
            )
        }
        if (state.entries.isEmpty()) {
            item { Text("Keine Einträge vorhanden.", modifier = Modifier.padding(16.dp)) }
        }
        items(state.entries, key = { it.id }) { entry ->
            AuditLogRow(entry)
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        }
        if (state.canLoadMore) {
            item {
                OutlinedButton(
                    onClick = onLoadMore,
                    enabled = !state.isLoadingMore,
                    modifier = Modifier.fillMaxWidth().padding(16.dp),
                ) { Text(if (state.isLoadingMore) "Lädt…" else "Ältere Einträge laden") }
            }
        }
    }
}

@Composable
private fun AuditLogRow(entry: OwnAuditLogEntry) {
    val title = entry.resourceType?.takeIf { it.isNotEmpty() }?.let { "${entry.action} · $it" } ?: entry.action
    val time = Formatters.formatDateTime(entry.createdAt)
    val detail = entry.ipAddress?.takeIf { it.isNotEmpty() }?.let { "$time · $it" } ?: time
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp)) {
        Text(title, style = MaterialTheme.typography.bodyMedium, fontFamily = FontFamily.Monospace)
        Text(detail, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
