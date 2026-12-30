package lu.osc.oscar.domain

import kotlinx.coroutines.CancellationException
import lu.osc.oscar.data.ApiException
import java.io.IOException

/** Every screen loads live and shows loading / error-with-retry; this is the state it renders from. */
sealed interface Loadable<out T> {
    data object Loading : Loadable<Nothing>

    data class Success<T>(
        val data: T,
    ) : Loadable<T>

    data class Error(
        val message: String,
    ) : Loadable<Nothing>

    val dataOrNull: T?
        get() = (this as? Success<T>)?.data

    val isLoading: Boolean
        get() = this is Loading
}

/** The user-facing text of an exception; rethrows cancellation so callers never swallow it. */
fun Throwable.userMessage(fallback: String = "Unbekannter Fehler"): String =
    when (this) {
        is CancellationException -> throw this
        is ApiException -> message
        is IOException -> "Keine Verbindung zum Server."
        else -> message ?: fallback
    }

/** Runs [block] and wraps the outcome; `CancellationException` propagates. */
suspend fun <T> loadable(
    fallback: String = "Unbekannter Fehler",
    block: suspend () -> T,
): Loadable<T> =
    try {
        Loadable.Success(block())
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        Loadable.Error(e.userMessage(fallback))
    }
