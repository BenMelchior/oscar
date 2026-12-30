package lu.osc.oscar.ui.settings

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PersistableBundle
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
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.data.model.CalDavAccount
import lu.osc.oscar.data.model.CalDavAppPassword
import lu.osc.oscar.data.model.IssuedCalDavAppPassword
import lu.osc.oscar.data.model.User
import lu.osc.oscar.domain.CalDavSetup
import lu.osc.oscar.domain.Formatters
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState

private const val CALDAV_PERMISSION = "calendars:caldav"

/** Pre-API-33 spelling of `ClipDescription.EXTRA_IS_SENSITIVE`, which older keyboards still honour. */
private const val EXTRA_IS_SENSITIVE_COMPAT = "android.content.extra.IS_SENSITIVE"

/** "Kalender-Apps": app passwords for DAVx5, the device list and the DAVx5 hand-off. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CalDavSettingsScreen(
    user: User,
    onBack: () -> Unit,
    viewModel: CalDavSettingsViewModel = viewModel(factory = AppViewModelFactory),
) {
    val canUseCalDav = CALDAV_PERMISSION in user.permissions
    val state by viewModel.state.collectAsStateWithLifecycle()
    val context = LocalContext.current
    LaunchedEffect(canUseCalDav) {
        if (canUseCalDav) viewModel.start(CalDavSetup.defaultDeviceName(Build.MODEL))
    }
    LaunchedEffect(Unit) {
        viewModel.events.collect { event ->
            when (event) {
                is CalDavSettingsEvent.OpenDavx5 -> {
                    if (!openDavx5(context, event.uri, event.username, event.password)) {
                        openDavx5Store(context)
                    }
                }
            }
        }
    }

    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(state.message) {
        val message = state.message ?: return@LaunchedEffect
        snackbar.showSnackbar(message)
        viewModel.consumeMessage()
    }

    val copy: (String, String, Boolean) -> Unit = { label, value, sensitive ->
        copyToClipboard(context, label, value, sensitive)
        // Android 13+ confirms clipboard writes itself.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) viewModel.showMessage("$label kopiert.")
    }

    Scaffold(
        containerColor = Color.Transparent,
        snackbarHost = { SnackbarHost(snackbar) },
        topBar = {
            TopAppBar(
                title = { Text("Kalender-Apps") },
                navigationIcon = {
                    IconButton(
                        onClick = onBack,
                    ) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Profil") }
                },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = Color.Transparent),
            )
        },
    ) { padding ->
        if (!canUseCalDav) {
            CenteredHint("Du hast keine Berechtigung, Kalender-Apps einzurichten.", Modifier.padding(padding))
            return@Scaffold
        }
        PullToRefreshBox(
            isRefreshing = state.isRefreshing,
            onRefresh = viewModel::refresh,
            modifier = Modifier.fillMaxSize().padding(padding),
        ) {
            when (val account = state.account) {
                CalDavAccountState.Loading -> {
                    LoadingState(modifier = Modifier.fillMaxSize())
                }

                CalDavAccountState.Unavailable -> {
                    CenteredHint("Kalender-Apps sind derzeit nicht verfügbar.")
                }

                is CalDavAccountState.Error -> {
                    ErrorState(account.message, onRetry = viewModel::retry, modifier = Modifier.fillMaxSize())
                }

                is CalDavAccountState.Ready -> {
                    CalDavAccountContent(
                        account = account.account,
                        state = state,
                        viewModel = viewModel,
                        onSetUpDavx5 = {
                            if (isDavx5Installed(context)) {
                                viewModel.issue(handOffToDavx5 = true)
                            } else {
                                openDavx5Store(context)
                                viewModel.showMessage(
                                    "Installiere DAVx5 und tippe danach erneut auf „Mit DAVx5 einrichten“.",
                                )
                            }
                        },
                        onReopenDavx5 = { issued ->
                            val uri = state.davx5Uri
                            if (uri == null || !openDavx5(context, uri, issued.username, issued.password)) {
                                openDavx5Store(context)
                            }
                        },
                        onOpenUrl = { openUrl(context, it) },
                        onCopy = copy,
                    )
                }
            }
        }
    }

    state.pendingRevoke?.let { device ->
        AlertDialog(
            onDismissRequest = viewModel::cancelRevoke,
            title = { Text("Gerät entfernen?") },
            text = {
                Text(
                    "„${device.name}“ verliert sofort den Zugriff auf die Kalender. " +
                        "Das Gerät muss danach neu eingerichtet werden.",
                )
            },
            confirmButton = {
                TextButton(onClick = viewModel::confirmRevoke) {
                    Text("Entfernen", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = { TextButton(onClick = viewModel::cancelRevoke) { Text("Abbrechen") } },
        )
    }
}

@Composable
private fun CalDavAccountContent(
    account: CalDavAccount,
    state: CalDavSettingsUiState,
    viewModel: CalDavSettingsViewModel,
    onSetUpDavx5: () -> Unit,
    onReopenDavx5: (IssuedCalDavAppPassword) -> Unit,
    onOpenUrl: (String) -> Unit,
    onCopy: (label: String, value: String, sensitive: Boolean) -> Unit,
) {
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item {
            Column(Modifier.padding(horizontal = 4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text("Kalender-Apps", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
                Text(
                    "Abonniere die internen Kalender in der Kalender-App deines Telefons. " +
                        "Auf Android übernimmt DAVx5 die Synchronisation. Welche Kalender du siehst " +
                        "und bearbeiten darfst, entspricht deinen Rechten in Oscar.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        state.issued?.let { issued ->
            item(key = "issued") {
                GroupedSection(
                    title = "Zugangsdaten für „${issued.name}“",
                    footer =
                        "Das Passwort wird nur jetzt angezeigt. Falls DAVx5 die Felder nicht ausfüllt, " +
                            "wähle dort „Mit URL und Benutzername anmelden“ und kopiere die Werte hinein.",
                ) {
                    Column {
                        CredentialRow("Server-URL", issued.serverUrl) { onCopy("Server-URL", issued.serverUrl, false) }
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        CredentialRow("Benutzername", issued.username) {
                            onCopy("Benutzername", issued.username, false)
                        }
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        CredentialRow("Passwort", issued.password, monospace = true) {
                            onCopy("Passwort", issued.password, true)
                        }
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedButton(
                                onClick = { onReopenDavx5(issued) },
                                modifier = Modifier.fillMaxWidth(),
                            ) { Text("In DAVx5 öffnen") }
                            Button(
                                onClick = viewModel::dismissIssued,
                                modifier = Modifier.fillMaxWidth(),
                            ) { Text("Fertig") }
                        }
                    }
                }
            }
        }
        item(key = "add") {
            GroupedSection(
                title = "Gerät hinzufügen",
                footer =
                    "Erstellt ein eigenes Passwort für dieses Gerät und übergibt es an DAVx5. " +
                        "Mit „Nur Zugangsdaten anzeigen“ richtest du eine andere CalDAV-App ein.",
            ) {
                Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    OutlinedTextField(
                        value = state.deviceName,
                        onValueChange = viewModel::setDeviceName,
                        label = { Text("Gerätename") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    val canIssue = state.deviceName.isNotBlank() && !state.isIssuing
                    Button(
                        onClick = onSetUpDavx5,
                        enabled = canIssue,
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text(if (state.isIssuing) "Wird eingerichtet…" else "Mit DAVx5 einrichten") }
                    OutlinedButton(
                        onClick = { viewModel.issue(handOffToDavx5 = false) },
                        enabled = canIssue,
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("Nur Zugangsdaten anzeigen") }
                }
            }
        }
        item(key = "davx5") {
            GroupedSection(
                title = "DAVx5 installieren",
                footer = "DAVx5 ist kostenpflichtig im Play Store und kostenlos bei F-Droid.",
            ) {
                Row(
                    Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    TextButton(onClick = { onOpenUrl(CalDavSetup.PLAY_STORE_WEB_URL) }) { Text("Google Play") }
                    TextButton(onClick = { onOpenUrl(CalDavSetup.FDROID_URL) }) { Text("F-Droid") }
                }
            }
        }
        item(key = "server") {
            GroupedSection(title = "Server") {
                Column {
                    CredentialRow("Server-URL", account.serverUrl) { onCopy("Server-URL", account.serverUrl, false) }
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                    CredentialRow("Benutzername", account.username) {
                        onCopy("Benutzername", account.username, false)
                    }
                }
            }
        }
        item(key = "devices-header") {
            GroupedSection(title = "Geräte") {
                if (account.appPasswords.isEmpty()) {
                    Text(
                        "Noch keine Geräte eingerichtet.",
                        style = MaterialTheme.typography.bodyLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(12.dp),
                    )
                } else {
                    Column {
                        account.appPasswords.forEachIndexed { index, device ->
                            if (index > 0) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                            DeviceRow(
                                device = device,
                                isRevoking = state.revokingId == device.id,
                                onRevoke = { viewModel.requestRevoke(device) },
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun CredentialRow(
    label: String,
    value: String,
    monospace: Boolean = false,
    onCopy: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                label,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                value,
                style = MaterialTheme.typography.bodyLarge,
                fontFamily = if (monospace) FontFamily.Monospace else null,
            )
        }
        IconButton(onClick = onCopy) { Icon(Icons.Outlined.ContentCopy, contentDescription = "$label kopieren") }
    }
}

@Composable
private fun DeviceRow(
    device: CalDavAppPassword,
    isRevoking: Boolean,
    onRevoke: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(device.name, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
            Text(
                "${device.prefix}… · Erstellt ${Formatters.formatDateTime(device.createdAt)}",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                device.lastUsedAt?.let { "Zuletzt verwendet ${Formatters.formatDateTime(it)}" } ?: "Noch nie verwendet",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        IconButton(onClick = onRevoke, enabled = !isRevoking) {
            Icon(
                Icons.Outlined.Delete,
                contentDescription = "„${device.name}“ entfernen",
                tint = MaterialTheme.colorScheme.error,
            )
        }
    }
}

@Composable
private fun CenteredHint(
    text: String,
    modifier: Modifier = Modifier,
) {
    Box(modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
        Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

/** Needs the `<queries>` entry in the manifest; without it Android 11+ hides the package. */
private fun isDavx5Installed(context: Context): Boolean =
    context.packageManager.getLaunchIntentForPackage(CalDavSetup.DAVX5_PACKAGE) != null

/**
 * Opens DAVx5's login screen prefilled with URL and credentials. Pinned to the DAVx5 package so
 * the password extras never reach another app that claims `caldav(s)://`. `false` when DAVx5
 * is missing or does not handle the URL.
 */
private fun openDavx5(
    context: Context,
    uri: String,
    username: String,
    password: String,
): Boolean {
    val intent =
        Intent(Intent.ACTION_VIEW, Uri.parse(uri))
            .setPackage(CalDavSetup.DAVX5_PACKAGE)
            .putExtra(CalDavSetup.EXTRA_USERNAME, username)
            .putExtra(CalDavSetup.EXTRA_PASSWORD, password)
    return try {
        context.startActivity(intent)
        true
    } catch (e: ActivityNotFoundException) {
        false
    }
}

/** The Play Store app, else its website. */
private fun openDavx5Store(context: Context) {
    if (!openUrl(context, CalDavSetup.PLAY_STORE_MARKET_URL)) openUrl(context, CalDavSetup.PLAY_STORE_WEB_URL)
}

private fun openUrl(
    context: Context,
    url: String,
): Boolean =
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        true
    } catch (e: ActivityNotFoundException) {
        false
    }

/** The password is flagged sensitive so keyboards and the clipboard preview hide it. */
private fun copyToClipboard(
    context: Context,
    label: String,
    value: String,
    sensitive: Boolean,
) {
    val clipboard = context.getSystemService(ClipboardManager::class.java) ?: return
    val clip = ClipData.newPlainText(label, value)
    if (sensitive) {
        val key =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                ClipDescription.EXTRA_IS_SENSITIVE
            } else {
                EXTRA_IS_SENSITIVE_COMPAT
            }
        clip.description.extras = PersistableBundle().apply { putBoolean(key, true) }
    }
    clipboard.setPrimaryClip(clip)
}
