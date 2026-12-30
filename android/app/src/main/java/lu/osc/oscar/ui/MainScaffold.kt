package lu.osc.oscar.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CalendarMonth
import androidx.compose.material.icons.filled.EventNote
import androidx.compose.material.icons.filled.FormatListBulleted
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.filled.Schedule
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.EventNote
import androidx.compose.material.icons.outlined.FormatListBulleted
import androidx.compose.material.icons.outlined.GridView
import androidx.compose.material.icons.outlined.Schedule
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import lu.osc.oscar.R
import lu.osc.oscar.data.model.DemoInfo
import lu.osc.oscar.data.model.ServerAccount
import lu.osc.oscar.ui.components.AvatarImage
import lu.osc.oscar.ui.navigation.MainTab
import lu.osc.oscar.ui.theme.OscarBrand

private data class TabIcons(
    val active: ImageVector,
    val inactive: ImageVector,
)

private fun iconsFor(tab: MainTab): TabIcons =
    when (tab) {
        MainTab.OVERVIEW -> TabIcons(Icons.Filled.GridView, Icons.Outlined.GridView)
        MainTab.SHIFTS -> TabIcons(Icons.Filled.Schedule, Icons.Outlined.Schedule)
        MainTab.ROSTERS -> TabIcons(Icons.Filled.EventNote, Icons.Outlined.EventNote)
        MainTab.INTERVENTIONS -> TabIcons(Icons.Filled.FormatListBulleted, Icons.Outlined.FormatListBulleted)
        MainTab.CALENDAR -> TabIcons(Icons.Filled.CalendarMonth, Icons.Outlined.CalendarMonth)
    }

/**
 * The user's bar tabs plus the avatar menu (Einstellungen / Konto wechseln / Abmelden) of
 * `MainTabs.tsx`. The logo opens a drawer with every page; a page outside the bar shows with no
 * bar item selected.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MainScaffold(
    selectedTab: MainTab,
    barTabs: List<MainTab>,
    onTabSelected: (MainTab) -> Unit,
    avatar: ByteArray?,
    /** The other signed-in servers, one "Konto wechseln" entry each. */
    otherAccounts: List<ServerAccount>,
    onOpenSettings: () -> Unit,
    onSwitchAccount: (accountId: String) -> Unit,
    onSignOut: () -> Unit,
    /** Set on a public demo server: a slim banner under the top bar. */
    demo: DemoInfo? = null,
    content: @Composable (MainTab) -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }
    val drawerState = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val closeDrawer: () -> Unit = { scope.launch { drawerState.close() } }

    BackHandler(enabled = drawerState.isOpen, onBack = closeDrawer)

    ModalNavigationDrawer(
        drawerState = drawerState,
        // Edge swipes stay with the pagers inside the pages; the logo opens the drawer.
        gesturesEnabled = drawerState.isOpen,
        drawerContent = {
            AppDrawer(
                selectedTab = selectedTab,
                onTabSelected = { tab ->
                    closeDrawer()
                    onTabSelected(tab)
                },
                onOpenSettings = {
                    closeDrawer()
                    onOpenSettings()
                },
            )
        },
    ) {
        MainScaffoldContent(
            selectedTab = selectedTab,
            barTabs = barTabs,
            onTabSelected = onTabSelected,
            avatar = avatar,
            otherAccounts = otherAccounts,
            menuOpen = menuOpen,
            onMenuOpenChange = { menuOpen = it },
            onOpenDrawer = { scope.launch { drawerState.open() } },
            onOpenSettings = onOpenSettings,
            onSwitchAccount = onSwitchAccount,
            onSignOut = onSignOut,
            demo = demo,
            content = content,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun MainScaffoldContent(
    selectedTab: MainTab,
    barTabs: List<MainTab>,
    onTabSelected: (MainTab) -> Unit,
    avatar: ByteArray?,
    otherAccounts: List<ServerAccount>,
    menuOpen: Boolean,
    onMenuOpenChange: (Boolean) -> Unit,
    onOpenDrawer: () -> Unit,
    onOpenSettings: () -> Unit,
    onSwitchAccount: (accountId: String) -> Unit,
    onSignOut: () -> Unit,
    demo: DemoInfo?,
    content: @Composable (MainTab) -> Unit,
) {
    Scaffold(
        containerColor = Color.Transparent,
        topBar = {
            TopAppBar(
                title = { Text(selectedTab.title, style = MaterialTheme.typography.headlineSmall) },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = Color.Transparent),
                navigationIcon = {
                    IconButton(onClick = onOpenDrawer) {
                        OscarLogoTile(size = 28.dp, contentDescription = "Menü")
                    }
                },
                actions = {
                    Box {
                        IconButton(onClick = { onMenuOpenChange(true) }) {
                            AvatarImage(bytes = avatar, size = 32)
                        }
                        DropdownMenu(expanded = menuOpen, onDismissRequest = { onMenuOpenChange(false) }) {
                            DropdownMenuItem(
                                text = { Text("Einstellungen") },
                                onClick = {
                                    onMenuOpenChange(false)
                                    onOpenSettings()
                                },
                            )
                            if (otherAccounts.isNotEmpty()) {
                                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                Text(
                                    "Konto wechseln",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                                )
                                otherAccounts.forEach { other ->
                                    DropdownMenuItem(
                                        text = {
                                            Text(
                                                if (other.needsReauth) {
                                                    "${other.instanceName} · Anmeldung erneuern"
                                                } else {
                                                    other.instanceName
                                                },
                                            )
                                        },
                                        onClick = {
                                            onMenuOpenChange(false)
                                            onSwitchAccount(other.id)
                                        },
                                    )
                                }
                                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                            }
                            DropdownMenuItem(
                                text = { Text("Abmelden", color = MaterialTheme.colorScheme.error) },
                                onClick = {
                                    onMenuOpenChange(false)
                                    onSignOut()
                                },
                            )
                        }
                    }
                },
            )
        },
        bottomBar = {
            NavigationBar(containerColor = MaterialTheme.colorScheme.surfaceContainer) {
                barTabs.forEach { tab ->
                    val icons = iconsFor(tab)
                    val selected = tab == selectedTab
                    NavigationBarItem(
                        selected = selected,
                        onClick = { onTabSelected(tab) },
                        icon = { Icon(if (selected) icons.active else icons.inactive, contentDescription = tab.title) },
                        label = { Text(tab.title, maxLines = 1) },
                    )
                }
            }
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            if (demo != null) DemoBanner(demo)
            Box(Modifier.fillMaxWidth().weight(1f)) {
                content(selectedTab)
            }
        }
    }
}

@Composable
private fun DemoBanner(demo: DemoInfo) {
    Text(
        "Demo-Instanz — alle Daten werden täglich um ${demo.resetsAt} Uhr zurückgesetzt.",
        style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onTertiaryContainer,
        textAlign = TextAlign.Center,
        modifier =
            Modifier
                .fillMaxWidth()
                .background(MaterialTheme.colorScheme.tertiaryContainer)
                .padding(horizontal = 16.dp, vertical = 6.dp),
    )
}

/** Every page, the current one highlighted, then Einstellungen — the web's mobile menu sheet. */
@Composable
private fun AppDrawer(
    selectedTab: MainTab,
    onTabSelected: (MainTab) -> Unit,
    onOpenSettings: () -> Unit,
) {
    ModalDrawerSheet {
        Row(
            Modifier.padding(horizontal = 28.dp, vertical = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            OscarLogoTile(size = 32.dp, contentDescription = null)
            Text("Oscar", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
        }
        MainTab.entries.forEach { tab ->
            val icons = iconsFor(tab)
            val selected = tab == selectedTab
            NavigationDrawerItem(
                label = { Text(tab.title) },
                icon = { Icon(if (selected) icons.active else icons.inactive, contentDescription = null) },
                selected = selected,
                onClick = { onTabSelected(tab) },
                modifier = Modifier.padding(horizontal = 12.dp),
            )
        }
        HorizontalDivider(
            Modifier.padding(horizontal = 28.dp, vertical = 8.dp),
            color = MaterialTheme.colorScheme.outlineVariant,
        )
        NavigationDrawerItem(
            label = { Text("Einstellungen") },
            icon = { Icon(Icons.Outlined.Settings, contentDescription = null) },
            selected = false,
            onClick = onOpenSettings,
            modifier = Modifier.padding(horizontal = 12.dp),
        )
    }
}

/** The app-icon tile: white mark on the brand gradient. */
@Composable
private fun OscarLogoTile(
    size: Dp,
    contentDescription: String?,
) {
    Box(
        Modifier.size(size).clip(RoundedCornerShape(size * 0.225f)).background(OscarBrand.gradient),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painter = painterResource(R.drawable.ic_oscar_mark),
            contentDescription = contentDescription,
            tint = Color.White,
            modifier = Modifier.size(size * 0.84f),
        )
    }
}
