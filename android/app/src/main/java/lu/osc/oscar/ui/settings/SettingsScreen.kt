package lu.osc.oscar.ui.settings

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import lu.osc.oscar.data.AppTheme
import lu.osc.oscar.data.model.User
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.components.AvatarImage
import lu.osc.oscar.ui.components.OscarCard
import lu.osc.oscar.ui.components.SectionHeader
import lu.osc.oscar.ui.theme.LocalOscarColors
import java.io.ByteArrayOutputStream

private const val SUBSCRIBE_INTERVENTIONS_PERMISSION = "alarms:subscribe_interventions"
private const val CALDAV_PERMISSION = "calendars:caldav"
private const val AVATAR_MAX_EDGE = 1024
private const val SOURCE_CODE_URL = "https://github.com/BenMelchior/oscar"

/** Settings ("Profil"): the Expo `SettingsScreen.tsx` with its grouped sections. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(
    user: User,
    avatar: ByteArray?,
    onUserUpdated: (User) -> Unit,
    onAvatarChanged: () -> Unit,
    onAccountDeleted: () -> Unit,
    onBack: () -> Unit,
    onOpenDashboardSettings: () -> Unit,
    onOpenTabBarSettings: () -> Unit,
    onOpenNotificationSettings: () -> Unit,
    onOpenCalDavSettings: () -> Unit,
    onOpenAccounts: () -> Unit,
    onOpenAuditLog: () -> Unit,
    viewModel: SettingsViewModel = viewModel(factory = AppViewModelFactory),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(user) { viewModel.syncUser(user) }
    LaunchedEffect(Unit) {
        viewModel.events.collect { event ->
            when (event) {
                is SettingsEvent.UserUpdated -> onUserUpdated(event.user)
                SettingsEvent.AvatarChanged -> onAvatarChanged()
                SettingsEvent.AccountDeleted -> onAccountDeleted()
            }
        }
    }

    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(state.message) {
        val message = state.message ?: return@LaunchedEffect
        snackbar.showSnackbar(message)
        viewModel.consumeMessage()
    }

    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    val picker =
        rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
            if (uri == null) return@rememberLauncherForActivityResult
            scope.launch {
                val encoded = withContext(Dispatchers.IO) { readAvatar(context, uri) }
                if (encoded != null) viewModel.uploadAvatar(encoded, "image/jpeg")
            }
        }

    val saveExport =
        rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
            val json = state.exportJson
            if (uri == null || json == null) {
                viewModel.exportFinished(null)
                return@rememberLauncherForActivityResult
            }
            scope.launch {
                val saved =
                    withContext(Dispatchers.IO) {
                        runCatching {
                            val stream = context.contentResolver.openOutputStream(uri, "wt") ?: error("no stream")
                            stream.use { it.write(json.toByteArray(Charsets.UTF_8)) }
                        }.isSuccess
                    }
                viewModel.exportFinished(if (saved) "Daten gespeichert." else "Datei konnte nicht gespeichert werden.")
            }
        }
    LaunchedEffect(state.exportJson) {
        if (state.exportJson != null) saveExport.launch("oscar-meine-daten.json")
    }

    var confirmDelete by remember { mutableStateOf(false) }
    if (confirmDelete) {
        AlertDialog(
            onDismissRequest = { confirmDelete = false },
            title = { Text("Konto endgültig löschen?") },
            text = {
                Text(
                    "Dein Konto und deine persönlichen Daten auf diesem Server werden " +
                        "unwiderruflich gelöscht.",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmDelete = false
                        viewModel.deleteAccount()
                    },
                ) { Text("Konto löschen", color = MaterialTheme.colorScheme.error) }
            },
            dismissButton = { TextButton(onClick = { confirmDelete = false }) { Text("Abbrechen") } },
        )
    }

    val canSubscribe = SUBSCRIBE_INTERVENTIONS_PERMISSION in user.permissions
    val canUseCalDav = CALDAV_PERMISSION in user.permissions

    Scaffold(
        containerColor = Color.Transparent,
        snackbarHost = { SnackbarHost(snackbar) },
        topBar = {
            TopAppBar(
                title = { Text("Profil") },
                navigationIcon = {
                    IconButton(
                        onClick = onBack,
                    ) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Fertig") }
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
                GroupedSection(title = "Einstellungen") {
                    NavigationRow("Übersicht", onClick = onOpenDashboardSettings)
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                    NavigationRow("Navigationsleiste", onClick = onOpenTabBarSettings)
                    if (canSubscribe) {
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        NavigationRow("Benachrichtigungen", onClick = onOpenNotificationSettings)
                    }
                    if (canUseCalDav) {
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        NavigationRow("Kalender-Apps", onClick = onOpenCalDavSettings)
                    }
                }
            }
            item {
                GroupedSection(title = "Allgemein", footer = "Erscheinungsbild der App.") {
                    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(12.dp)) {
                        val options =
                            listOf(
                                AppTheme.LIGHT to "Hell",
                                AppTheme.DARK to "Dunkel",
                                AppTheme.SYSTEM to "System",
                            )
                        options.forEachIndexed { index, (theme, label) ->
                            SegmentedButton(
                                selected = state.theme == theme,
                                onClick = { viewModel.setTheme(theme) },
                                shape = SegmentedButtonDefaults.itemShape(index = index, count = options.size),
                            ) { Text(label) }
                        }
                    }
                }
            }
            item {
                GroupedSection(title = "Konten", footer = "Mehrere Oscar-Server auf diesem Gerät.") {
                    NavigationRow("Konten verwalten", onClick = onOpenAccounts)
                }
            }
            item {
                GroupedSection(
                    title = "Mobile App",
                    footer = "Sende eine Testbenachrichtigung an alle mit diesem Konto registrierten Mobilgeräte.",
                ) {
                    OutlinedButton(
                        onClick = viewModel::sendTestPush,
                        enabled = !state.isSendingTest,
                        modifier = Modifier.fillMaxWidth().padding(12.dp),
                    ) { Text(if (state.isSendingTest) "Senden…" else "Testbenachrichtigung senden") }
                }
            }
            item {
                Column(Modifier.padding(horizontal = 4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("Profil", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
                    Text(
                        user.name + (user.handle.takeIf { it.isNotEmpty() }?.let { " · @$it" } ?: ""),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            item {
                GroupedSection(
                    title = "E-Mail-Adresse",
                    footer = "Die E-Mail wird für Magic Link und Code-Anmeldung verwendet.",
                ) {
                    Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        OutlinedTextField(
                            value = state.email,
                            onValueChange = viewModel::setEmail,
                            placeholder = { Text("E-Mail") },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Button(
                            onClick = viewModel::saveEmail,
                            enabled = state.emailDirty && state.emailLooksValid && !state.isSavingEmail,
                            modifier = Modifier.fillMaxWidth(),
                        ) { Text(if (state.isSavingEmail) "Speichern…" else "Speichern") }
                    }
                }
            }
            item {
                GroupedSection(title = "Profilbild") {
                    Column(
                        Modifier.fillMaxWidth().padding(16.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        AvatarImage(
                            bytes = avatar,
                            size = 112,
                            modifier =
                                Modifier.border(
                                    2.dp,
                                    if (avatar !=
                                        null
                                    ) {
                                        MaterialTheme.colorScheme.primary
                                    } else {
                                        LocalOscarColors.current.border
                                    },
                                    CircleShape,
                                ),
                        )
                        OutlinedButton(
                            onClick = {
                                picker.launch(
                                    PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly),
                                )
                            },
                            enabled = !state.isUploadingAvatar,
                            modifier = Modifier.fillMaxWidth(),
                        ) { Text(if (state.isUploadingAvatar) "Wird hochgeladen…" else "Bild auswählen") }
                        if (user.hasAvatar) {
                            OutlinedButton(
                                onClick = viewModel::removeAvatar,
                                modifier = Modifier.fillMaxWidth(),
                            ) { Text("Entfernen") }
                        }
                    }
                }
            }
            item {
                GroupedSection(
                    title = "Meine Daten",
                    footer = "Alles, was dieser Server über dich speichert, als JSON-Datei zum Speichern.",
                ) {
                    OutlinedButton(
                        onClick = viewModel::exportMyData,
                        enabled = !state.isExporting,
                        modifier = Modifier.fillMaxWidth().padding(12.dp),
                    ) { Text(if (state.isExporting) "Wird vorbereitet…" else "Meine Daten herunterladen") }
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                    NavigationRow("Mein Aktivitätsprotokoll", onClick = onOpenAuditLog)
                }
            }
            item {
                GroupedSection(
                    title = "Konto löschen",
                    footer =
                        "Löscht dein Konto auf diesem Server unwiderruflich: Name, E-Mail, Profilbild, " +
                            "Gruppenzuordnungen, Sitzungen und Geräte. Deine Rückmeldungen und Teilnahmen " +
                            "bleiben anonym erhalten, ebenso die Einsatzdaten der Feuerwehr.",
                ) {
                    OutlinedButton(
                        onClick = { confirmDelete = true },
                        enabled = !state.isDeletingAccount,
                        colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
                        modifier = Modifier.fillMaxWidth().padding(12.dp),
                    ) { Text(if (state.isDeletingAccount) "Löschen…" else "Konto löschen") }
                }
            }
            item {
                GroupedSection(title = "Über") {
                    if (state.privacyUrl.startsWith("https://")) {
                        NavigationRow("Datenschutz", onClick = { openUrl(context, state.privacyUrl) })
                        HorizontalDivider()
                    }
                    if (state.imprintUrl.startsWith("https://")) {
                        NavigationRow("Impressum", onClick = { openUrl(context, state.imprintUrl) })
                        HorizontalDivider()
                    }
                    NavigationRow(
                        "Quellcode",
                        supporting = "Oscar ist Open Source (AGPL-3.0)",
                        onClick = { openUrl(context, SOURCE_CODE_URL) },
                    )
                }
            }
        }
    }
}

/** Opens a link in the browser (also AGPL-3.0 §13: users are offered the source). No-op without one. */
private fun openUrl(
    context: Context,
    url: String,
) {
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
    } catch (e: ActivityNotFoundException) {
        // Nothing to open it with.
    }
}

/** Decodes the picked image and re-encodes it as a ≤1024 px JPEG, well under the 5 MB limit. */
private fun readAvatar(
    context: Context,
    uri: Uri,
): ByteArray? {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    context.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, bounds) }
    if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
    // Power-of-two subsampling to at most 2x the target edge, then an exact scale below.
    var sample = 1
    while (maxOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= AVATAR_MAX_EDGE * 2) sample *= 2
    val options = BitmapFactory.Options().apply { inSampleSize = sample }
    val original =
        context.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, options) }
            ?: return null
    val scale = AVATAR_MAX_EDGE.toFloat() / maxOf(original.width, original.height)
    val bitmap =
        if (scale < 1f) {
            Bitmap.createScaledBitmap(
                original,
                (original.width * scale).toInt(),
                (original.height * scale).toInt(),
                true,
            )
        } else {
            original
        }
    return ByteArrayOutputStream().use { out ->
        bitmap.compress(Bitmap.CompressFormat.JPEG, 90, out)
        out.toByteArray()
    }
}

/** iOS-style grouped list section: uppercase title, white card, footnote. */
@Composable
fun GroupedSection(
    title: String? = null,
    footer: String? = null,
    content: @Composable () -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (title != null) SectionHeader(title, modifier = Modifier.padding(start = 4.dp))
        OscarCard(contentPadding = PaddingValues(0.dp)) { content() }
        if (footer != null) {
            Text(
                footer,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
        }
    }
}

@Composable
private fun NavigationRow(
    label: String,
    supporting: String? = null,
    onClick: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(label, style = MaterialTheme.typography.bodyLarge)
            if (supporting != null) {
                Text(
                    supporting,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        Icon(
            Icons.AutoMirrored.Filled.KeyboardArrowRight,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
