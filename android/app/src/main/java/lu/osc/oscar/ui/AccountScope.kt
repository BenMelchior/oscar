package lu.osc.oscar.ui

import android.app.Application
import androidx.lifecycle.HasDefaultViewModelProviderFactory
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelProvider.AndroidViewModelFactory.Companion.APPLICATION_KEY
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.CreationExtras
import androidx.lifecycle.viewmodel.MutableCreationExtras

/**
 * One [ViewModelStore] per server account, retained across configuration changes like any
 * Activity-scoped ViewModel. The signed-in subtree (`OscarNavHost` and the NavController's
 * back-stack entries) creates its ViewModels in the active account's store; switching accounts
 * clears the previous store, so no ViewModel — and no list, badge or avatar it holds — outlives
 * its server. Plain `viewModel(key = accountId)` would keep the old instances alive in the
 * Activity until it finishes.
 */
class AccountScopeHolder : ViewModel() {
    private val stores = mutableMapOf<String, ViewModelStore>()

    fun store(accountId: String): ViewModelStore = stores.getOrPut(accountId) { ViewModelStore() }

    /** Clears every store but [accountId]'s (`null` clears all, e.g. on the login screen). */
    fun retainOnly(accountId: String?) {
        val stale = stores.keys.filter { it != accountId }
        for (id in stale) stores.remove(id)?.clear()
    }

    override fun onCleared() {
        retainOnly(null)
    }
}

/** The owner `viewModel()` sees inside the signed-in subtree; carries the Application for [AppViewModelFactory]. */
class AccountViewModelStoreOwner(
    override val viewModelStore: ViewModelStore,
    private val application: Application,
) : ViewModelStoreOwner,
    HasDefaultViewModelProviderFactory {
    override val defaultViewModelProviderFactory: ViewModelProvider.Factory get() = AppViewModelFactory

    override val defaultViewModelCreationExtras: CreationExtras
        get() = MutableCreationExtras().apply { set(APPLICATION_KEY, application) }
}
