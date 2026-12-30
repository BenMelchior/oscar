package lu.osc.oscar.ui

import android.app.Application
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.AppContainer
import lu.osc.oscar.ui.components.BrandSplash
import lu.osc.oscar.ui.login.LoginScreen
import lu.osc.oscar.ui.login.SessionViewModel
import lu.osc.oscar.ui.navigation.OscarNavHost

/**
 * Root switch: restoring → brand splash, signed in → NavHost with the tab scaffold (rebuilt per
 * account), else login. "Server hinzufügen" and a background account's re-login show the login
 * on top of the session, which stays signed in until the new login succeeds.
 */
@Composable
fun OscarApp(
    sessionViewModel: SessionViewModel,
    container: AppContainer,
) {
    val state by sessionViewModel.state.collectAsStateWithLifecycle()
    val user = state.user
    val account = state.account
    val scopes: AccountScopeHolder = viewModel()
    val application = LocalContext.current.applicationContext as Application

    // Runs after the new account's subtree is composed, so the old one is already gone.
    LaunchedEffect(state.sessionKey) { scopes.retainOnly(state.sessionKey) }

    when {
        state.isLoading -> {
            BrandSplash()
        }

        user != null && account != null -> {
            Box(Modifier.fillMaxSize()) {
                val sessionKey = state.sessionKey ?: account.id
                key(sessionKey) {
                    val owner =
                        remember(sessionKey) { AccountViewModelStoreOwner(scopes.store(sessionKey), application) }
                    CompositionLocalProvider(LocalViewModelStoreOwner provides owner) {
                        OscarNavHost(
                            user = user,
                            account = account,
                            avatar = state.avatar,
                            sessionViewModel = sessionViewModel,
                            container = container,
                        )
                    }
                }
                if (state.showsLogin) {
                    BackHandler(onBack = sessionViewModel::cancelLogin)
                    // A Surface swallows touches, so the session underneath cannot be reached.
                    Surface(Modifier.fillMaxSize()) {
                        LoginScreen(state = state, viewModel = sessionViewModel)
                    }
                }
            }
        }

        else -> {
            LoginScreen(state = state, viewModel = sessionViewModel)
        }
    }
}
