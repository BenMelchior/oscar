package lu.osc.oscar.ui.login

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.MailOutline
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import lu.osc.oscar.BuildConfig
import lu.osc.oscar.R
import lu.osc.oscar.data.model.DemoInfo
import lu.osc.oscar.data.model.ServerAccount
import lu.osc.oscar.ui.components.BrandButton
import lu.osc.oscar.ui.components.OscarCard
import lu.osc.oscar.ui.theme.LocalOscarColors
import lu.osc.oscar.ui.theme.OscarBrand

private const val CODE_LENGTH = 6

private enum class LoginStep { SERVER, EMAIL, CODE }

private fun stepOf(state: SessionUiState): LoginStep =
    when {
        state.awaitingCodeFor != null -> LoginStep.CODE
        state.pendingServer != null -> LoginStep.EMAIL
        else -> LoginStep.SERVER
    }

/**
 * Passwordless login in three steps: the instance (its web address, which `ServerResolver`
 * turns into the API; `/api/public/instance` says who it is), the
 * email, then the 6-digit code (the mail's link opens the web app; the app ignores it).
 * Both are minted together and consuming one invalidates the other. In reauth mode the server
 * step is skipped; shown on top of a session (add / re-login) it can be cancelled.
 */
@Composable
fun LoginScreen(
    state: SessionUiState,
    viewModel: SessionViewModel,
) {
    var server by rememberSaveable { mutableStateOf(BuildConfig.API_BASE_URL) }
    var email by rememberSaveable { mutableStateOf("") }
    var code by rememberSaveable { mutableStateOf("") }
    val step = stepOf(state)
    val reauth = state.reauthAccount
    val awaitingCodeFor = state.awaitingCodeFor

    // `oscar://add-server`: the address arrives filled in; the ViewModel is already checking it.
    LaunchedEffect(state.requestedServer) {
        state.requestedServer?.let {
            server = it
            viewModel.consumeRequestedServer()
        }
    }
    // A new code request starts with an empty code field.
    LaunchedEffect(awaitingCodeFor) { code = "" }
    // Re-login: the entry's email is the likely one.
    LaunchedEffect(reauth?.id) { reauth?.email?.let { if (it.isNotBlank()) email = it } }

    val submittable =
        when (step) {
            LoginStep.SERVER -> server.isNotBlank()
            LoginStep.EMAIL -> email.contains("@")
            LoginStep.CODE -> code.length == CODE_LENGTH
        }
    val submit = {
        when (step) {
            LoginStep.SERVER -> viewModel.checkServer(server)
            LoginStep.EMAIL -> viewModel.requestCode(email.trim())
            LoginStep.CODE -> viewModel.verifyCode(code)
        }
    }

    Column(
        modifier =
            Modifier
                .fillMaxSize()
                .background(MaterialTheme.colorScheme.background)
                .safeDrawingPadding()
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp, vertical = 32.dp),
        verticalArrangement = Arrangement.spacedBy(24.dp),
    ) {
        LoginHero()

        OscarCard {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                when (step) {
                    LoginStep.SERVER -> {
                        ServerStep(
                            server = server,
                            onServerChange = { server = it },
                            enabled = !state.isSending,
                            onSubmit = { if (submittable) submit() },
                        )
                    }

                    LoginStep.EMAIL -> {
                        EmailStep(
                            instanceName = state.pendingServer?.name.orEmpty(),
                            host = state.pendingBaseUrl?.substringAfter("://").orEmpty(),
                            reauth = reauth,
                            email = email,
                            onEmailChange = { email = it },
                            enabled = !state.isSending,
                            onSubmit = { if (submittable) submit() },
                            onChangeServer = viewModel::resetServer,
                        )
                    }

                    LoginStep.CODE -> {
                        CodeStep(
                            email = awaitingCodeFor.orEmpty(),
                            code = code,
                            onCodeChange = { code = it },
                            enabled = !state.isSending,
                            onSubmit = submit,
                            onChangeEmail = viewModel::resetLogin,
                        )
                    }
                }

                state.errorMessage?.let { message -> ErrorRow(message) }

                BrandButton(
                    label =
                        when (step) {
                            LoginStep.SERVER -> "Adresse prüfen"
                            LoginStep.EMAIL -> "Mit E-Mail fortfahren"
                            LoginStep.CODE -> "Anmelden"
                        },
                    onClick = submit,
                    enabled = submittable,
                    loading = state.isSending,
                )

                if (state.isSignedIn) {
                    // Add / re-login on top of a session: back to it.
                    TextButton(
                        onClick = viewModel::cancelLogin,
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("Abbrechen") }
                } else if (reauth != null) {
                    OtherAccountsActions(
                        others = state.accounts.filter { it.id != reauth.id && !it.needsReauth },
                        enabled = !state.isSending,
                        onSwitch = { viewModel.switchTo(it) },
                        onLeaveReauth = viewModel::leaveReauth,
                    )
                }
            }
        }

        // A public demo server publishes its admin login; old app versions ignore it and the
        // credentials can still be typed by hand.
        val demo = state.pendingServer?.demo
        if (step == LoginStep.EMAIL && demo != null) {
            DemoCard(demo = demo, enabled = !state.isSending, onSignIn = viewModel::signInAsDemo)
        }

        Text(
            "Passwortlose Anmeldung · Link und Code sind 15 Minuten gültig.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun LoginHero() {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Box(
            modifier =
                Modifier
                    .size(88.dp)
                    .clip(RoundedCornerShape(22.dp))
                    .background(OscarBrand.gradient),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                painter = painterResource(R.drawable.ic_oscar_mark),
                contentDescription = null,
                tint = Color.White,
                modifier = Modifier.size(64.dp),
            )
        }
        Text(
            "Oscar",
            style = MaterialTheme.typography.headlineLarge,
            modifier = Modifier.padding(top = 12.dp),
        )
        Text(
            "Feuerwehr-Dienstinformationssystem",
            style = MaterialTheme.typography.titleMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            "Alarme, Rückmeldungen und Dienstpläne – in Echtzeit.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun ServerStep(
    server: String,
    onServerChange: (String) -> Unit,
    enabled: Boolean,
    onSubmit: () -> Unit,
) {
    Text("Instanz auswählen", style = MaterialTheme.typography.titleLarge)
    Text(
        "Gib die Adresse ein, unter der du Oscar im Browser öffnest. Du kannst später weitere Instanzen hinzufügen.",
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    OutlinedTextField(
        value = server,
        onValueChange = onServerChange,
        label = { Text("Adresse") },
        placeholder = { Text("oscar.feuerwehr.example") },
        leadingIcon = { Icon(Icons.Outlined.Language, contentDescription = null) },
        singleLine = true,
        enabled = enabled,
        shape = RoundedCornerShape(12.dp),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
        keyboardActions = KeyboardActions(onGo = { onSubmit() }),
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun EmailStep(
    instanceName: String,
    host: String,
    reauth: ServerAccount?,
    email: String,
    onEmailChange: (String) -> Unit,
    enabled: Boolean,
    onSubmit: () -> Unit,
    onChangeServer: () -> Unit,
) {
    Text(
        if (reauth != null) "Anmeldung für ${reauth.instanceName} erneuern" else "Willkommen zurück",
        style = MaterialTheme.typography.titleLarge,
    )
    Text(
        buildAnnotatedString {
            append("Anmeldung bei ")
            withStyle(SpanStyle(fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.onSurface)) {
                append(instanceName)
            }
            if (host.isNotEmpty()) append(" ($host)")
            append(". Gib deine E-Mail ein. Wir senden dir einen Magic Link und einen 6-stelligen Code.")
        },
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    OutlinedTextField(
        value = email,
        onValueChange = onEmailChange,
        label = { Text("E-Mail") },
        placeholder = { Text("name@feuerwehr.example") },
        leadingIcon = { Icon(Icons.Outlined.MailOutline, contentDescription = null) },
        singleLine = true,
        enabled = enabled,
        shape = RoundedCornerShape(12.dp),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email, imeAction = ImeAction.Send),
        keyboardActions = KeyboardActions(onSend = { onSubmit() }),
        modifier = Modifier.fillMaxWidth(),
    )
    if (reauth == null) {
        TextButton(onClick = onChangeServer, enabled = enabled) {
            Text("Anderen Server verwenden")
        }
    }
}

@Composable
private fun DemoCard(
    demo: DemoInfo,
    enabled: Boolean,
    onSignIn: () -> Unit,
) {
    OscarCard {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("Demo-Zugang", style = MaterialTheme.typography.titleLarge)
            Text(
                "Dieser Server ist eine öffentliche Demo-Instanz. Melde dich mit dem veröffentlichten " +
                    "Admin-Zugang an.",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            DemoCredential(label = "E-Mail", value = demo.loginEmail)
            DemoCredential(label = "Code", value = demo.loginCode)
            Text(
                "Alle Daten werden täglich um ${demo.resetsAt} Uhr zurückgesetzt.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            BrandButton(label = "Als Demo-Admin anmelden", onClick = onSignIn, enabled = enabled)
        }
    }
}

@Composable
private fun DemoCredential(
    label: String,
    value: String,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(
            label,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.width(56.dp),
        )
        Text(value, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
    }
}

/** Signed-out reauth login: switch to another usable account, or start over at the server step. */
@Composable
private fun OtherAccountsActions(
    others: List<ServerAccount>,
    enabled: Boolean,
    onSwitch: (accountId: String) -> Unit,
    onLeaveReauth: () -> Unit,
) {
    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
        others.forEach { other ->
            TextButton(onClick = { onSwitch(other.id) }, enabled = enabled) {
                Text("Zu ${other.instanceName} wechseln")
            }
        }
        TextButton(onClick = onLeaveReauth, enabled = enabled) {
            Text("Anderes Konto verwenden")
        }
    }
}

@Composable
private fun CodeStep(
    email: String,
    code: String,
    onCodeChange: (String) -> Unit,
    enabled: Boolean,
    onSubmit: () -> Unit,
    onChangeEmail: () -> Unit,
) {
    // Auto-submit once the sixth digit lands; an effect, so it never fires during composition.
    LaunchedEffect(code) {
        if (code.length == CODE_LENGTH && enabled) onSubmit()
    }

    Text("Prüfe deine E-Mails", style = MaterialTheme.typography.titleLarge)
    Text(
        buildAnnotatedString {
            append("Wir haben einen 6-stelligen Code gesendet an ")
            withStyle(SpanStyle(fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.onSurface)) {
                append(email)
            }
        },
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    CodeInput(code = code, onCodeChange = onCodeChange, enabled = enabled)
    TextButton(onClick = onChangeEmail, enabled = enabled) {
        Text("Andere E-Mail verwenden")
    }
}

/** Six digit boxes drawn over an invisible text field that owns the keyboard and the value. */
@Composable
private fun CodeInput(
    code: String,
    onCodeChange: (String) -> Unit,
    enabled: Boolean,
) {
    val border = LocalOscarColors.current.border
    val primary = MaterialTheme.colorScheme.primary
    BasicTextField(
        value = code,
        onValueChange = { onCodeChange(it.filter(Char::isDigit).take(CODE_LENGTH)) },
        enabled = enabled,
        singleLine = true,
        textStyle = TextStyle(color = Color.Transparent),
        cursorBrush = SolidColor(Color.Transparent),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword, imeAction = ImeAction.Done),
        modifier = Modifier.fillMaxWidth(),
        decorationBox = { innerField ->
            Box {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    repeat(CODE_LENGTH) { index ->
                        val active = index == code.length.coerceAtMost(CODE_LENGTH - 1)
                        Box(
                            modifier =
                                Modifier
                                    .width(44.dp)
                                    .height(52.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(MaterialTheme.colorScheme.surfaceContainerHighest)
                                    .border(
                                        width = if (active) 2.dp else 1.dp,
                                        color = if (active) primary else border,
                                        shape = RoundedCornerShape(12.dp),
                                    ),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                code.getOrNull(index)?.toString().orEmpty(),
                                style = MaterialTheme.typography.titleLarge,
                            )
                        }
                    }
                }
                // Keeps the field focusable and the keyboard attached without drawing text.
                Box(Modifier.fillMaxWidth().height(52.dp)) { innerField() }
            }
        },
    )
}

@Composable
private fun ErrorRow(message: String) {
    Text(
        message,
        color = MaterialTheme.colorScheme.onErrorContainer,
        style = MaterialTheme.typography.bodyMedium,
        modifier =
            Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(10.dp))
                .background(MaterialTheme.colorScheme.errorContainer)
                .padding(horizontal = 12.dp, vertical = 10.dp),
    )
}
