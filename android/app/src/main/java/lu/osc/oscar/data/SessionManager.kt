package lu.osc.oscar.data

import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.FlowCollector
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import lu.osc.oscar.data.model.ServerAccount

/**
 * The active account and its client, derived from [AccountStore] and [ClientRegistry] without a
 * coroutine scope: `value` always reflects the store synchronously, so a ViewModel created right
 * after a switch gets the new server's client, never a stale one.
 */
class SessionManager(
    private val accountStore: AccountStore,
    private val registry: ClientRegistry,
) {
    val activeAccount: StateFlow<ServerAccount?> = DerivedStateFlow(accountStore.state) { it.active }

    /** `null` only while no account is active (login screen). */
    val activeClient: StateFlow<ApiClient?> =
        DerivedStateFlow(accountStore.state) { state -> state.active?.let(registry::client) }
}

/** A [StateFlow] computed from another one on every read and every emission. */
private class DerivedStateFlow<T, R>(
    private val source: StateFlow<T>,
    private val transform: (T) -> R,
) : StateFlow<R> {
    override val value: R get() = transform(source.value)

    override val replayCache: List<R> get() = listOf(value)

    override suspend fun collect(collector: FlowCollector<R>): Nothing {
        source.map(transform).distinctUntilChanged().collect(collector)
        awaitCancellation()
    }
}
