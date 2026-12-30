package lu.osc.oscar.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.AddCircle
import androidx.compose.material.icons.filled.DragIndicator
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.RemoveCircle
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.model.User
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.navigation.MainTab

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TabBarSettingsScreen(
    user: User,
    onUserUpdated: (User) -> Unit,
    onBack: () -> Unit,
    viewModel: TabBarSettingsViewModel = viewModel(factory = AppViewModelFactory),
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

    Scaffold(
        containerColor = Color.Transparent,
        snackbarHost = { SnackbarHost(snackbar) },
        topBar = {
            TopAppBar(
                title = { Text("Navigationsleiste") },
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
                    Text("Navigationsleiste", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
                    Text(
                        "Wähle die Seiten für die Leiste unten und ihre Reihenfolge. " +
                            "Alle Seiten bleiben über das Logo oben links erreichbar.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            item {
                GroupedSection(
                    title = "In der Leiste",
                    footer =
                        "Halte den Griff gedrückt und ziehe, oder nutze die Pfeile. " +
                            "Übersicht und Dienstpläne sind immer sichtbar.",
                ) {
                    BarOrderList(
                        tabs = state.tabs,
                        onPreviewMove = viewModel::previewMove,
                        onDragEnd = viewModel::save,
                        onMove = viewModel::move,
                        onRemove = viewModel::remove,
                    )
                }
            }
            if (state.hiddenTabs.isNotEmpty()) {
                item {
                    GroupedSection(title = "Weitere Seiten") {
                        Column {
                            state.hiddenTabs.forEachIndexed { index, tab ->
                                if (index > 0) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                Row(
                                    Modifier.fillMaxWidth().padding(
                                        start = 16.dp,
                                        end = 4.dp,
                                        top = 4.dp,
                                        bottom = 4.dp,
                                    ),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        tab.title,
                                        style = MaterialTheme.typography.bodyLarge,
                                        modifier = Modifier.weight(1f),
                                    )
                                    IconButton(onClick = { viewModel.add(tab) }) {
                                        Icon(
                                            Icons.Filled.AddCircle,
                                            contentDescription = "${tab.title} zur Leiste hinzufügen",
                                            tint = MaterialTheme.colorScheme.primary,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/**
 * The bar in order. A long press on the handle drags the row; it swaps with a neighbour once the
 * drag crosses that neighbour's midpoint, and the order saves on release. Up/down buttons are
 * the accessible alternative, as in [DashboardWidgetOrderList].
 */
@Composable
private fun BarOrderList(
    tabs: List<MainTab>,
    onPreviewMove: (fromIndex: Int, toIndex: Int) -> Unit,
    onDragEnd: () -> Unit,
    onMove: (fromIndex: Int, toIndex: Int) -> Unit,
    onRemove: (MainTab) -> Unit,
) {
    val latestTabs by rememberUpdatedState(tabs)
    var dragged by remember { mutableStateOf<MainTab?>(null) }
    var dragY by remember { mutableFloatStateOf(0f) }
    val heights = remember { mutableStateMapOf<MainTab, Int>() }

    Column {
        tabs.forEachIndexed { index, tab ->
            // Keyed, so a row keeps its drag gesture while it moves through the list.
            key(tab) {
                if (index > 0) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                val isDragged = tab == dragged
                Row(
                    Modifier
                        .fillMaxWidth()
                        .zIndex(if (isDragged) 1f else 0f)
                        .graphicsLayer { translationY = if (isDragged) dragY else 0f }
                        .background(
                            if (isDragged) MaterialTheme.colorScheme.surfaceContainerHighest else Color.Transparent,
                        ).onSizeChanged { heights[tab] = it.height }
                        .padding(start = 4.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        Icons.Filled.DragIndicator,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier =
                            Modifier
                                .padding(8.dp)
                                .size(24.dp)
                                .pointerInput(tab) {
                                    detectDragGesturesAfterLongPress(
                                        onDragStart = {
                                            dragged = tab
                                            dragY = 0f
                                        },
                                        onDragEnd = {
                                            dragged = null
                                            dragY = 0f
                                            onDragEnd()
                                        },
                                        onDragCancel = {
                                            dragged = null
                                            dragY = 0f
                                            onDragEnd()
                                        },
                                        onDrag = { change, amount ->
                                            change.consume()
                                            dragY += amount.y
                                            val list = latestTabs
                                            val at = list.indexOf(tab)
                                            if (dragY > 0 && at < list.lastIndex) {
                                                val next =
                                                    heights[list[at + 1]] ?: return@detectDragGesturesAfterLongPress
                                                if (dragY > next / 2f) {
                                                    onPreviewMove(at, at + 1)
                                                    dragY -= next
                                                }
                                            } else if (dragY < 0 && at > 0) {
                                                val previous =
                                                    heights[list[at - 1]] ?: return@detectDragGesturesAfterLongPress
                                                if (-dragY > previous / 2f) {
                                                    onPreviewMove(at, at - 1)
                                                    dragY += previous
                                                }
                                            }
                                        },
                                    )
                                },
                    )
                    Text(tab.title, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
                    if (tab.isRequired) {
                        Text(
                            "immer sichtbar",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Icon(
                            Icons.Filled.Lock,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(horizontal = 12.dp).size(18.dp),
                        )
                    } else {
                        IconButton(onClick = { onRemove(tab) }) {
                            Icon(
                                Icons.Filled.RemoveCircle,
                                contentDescription = "${tab.title} aus der Leiste entfernen",
                                tint = MaterialTheme.colorScheme.error,
                            )
                        }
                    }
                    IconButton(onClick = { onMove(index, index - 1) }, enabled = index > 0) {
                        Icon(Icons.Filled.KeyboardArrowUp, contentDescription = "${tab.title} nach oben")
                    }
                    IconButton(onClick = { onMove(index, index + 1) }, enabled = index < tabs.lastIndex) {
                        Icon(Icons.Filled.KeyboardArrowDown, contentDescription = "${tab.title} nach unten")
                    }
                }
            }
        }
    }
}
