package lu.osc.oscar.ui.interventions

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.data.TileAccess
import lu.osc.oscar.data.model.InterventionDetail
import lu.osc.oscar.domain.Coordinates
import lu.osc.oscar.domain.InterventionMaps
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.domain.loadable

data class InterventionDetailUiState(
    val detail: Loadable<InterventionDetail> = Loadable.Loading,
    /** `Success(null)` = no map data; coordinates always come from the backend, never a geocoder. */
    val coordinates: Loadable<Coordinates?> = Loadable.Loading,
    val isRefreshing: Boolean = false,
    /** Set once there are coordinates: tiles load through the backend with this token. */
    val tileAccess: TileAccess? = null,
)

/** Detail and map; the feedback block loads separately in [AlarmResponseViewModel]. */
class InterventionDetailViewModel(
    private val client: ApiClient,
) : ViewModel() {
    private val _state = MutableStateFlow(InterventionDetailUiState())
    val state: StateFlow<InterventionDetailUiState> = _state.asStateFlow()

    private var alarmId: String? = null

    fun start(alarmId: String) {
        if (this.alarmId == alarmId) return
        this.alarmId = alarmId
        viewModelScope.launch { load() }
    }

    fun retry() {
        _state.update {
            it.copy(detail = Loadable.Loading, coordinates = Loadable.Loading)
        }
        viewModelScope.launch { load() }
    }

    fun refresh() {
        viewModelScope.launch {
            _state.update { it.copy(isRefreshing = true) }
            try {
                load()
            } finally {
                _state.update { it.copy(isRefreshing = false) }
            }
        }
    }

    private suspend fun load() {
        val id = alarmId ?: return
        coroutineScope {
            // The tile token (one cheap authorized call) is fetched alongside the detail, not after
            // the coordinates are known, so the map can start drawing as soon as they arrive.
            // Token refreshes are serialized inside the client, so the two calls cannot race.
            launch { loadTileAccess() }
            val result = loadable("Einsatz konnte nicht geladen werden") { client.intervention(id) }
            _state.update { it.copy(detail = result) }
            if (result is Loadable.Success) resolveCoordinates(result.data)
        }
    }

    /** `resolveInterventionCoordinates`: detail coordinates first, else `GET /api/alarms/{id}/location`. */
    private suspend fun resolveCoordinates(detail: InterventionDetail) {
        val own = InterventionMaps.coordinatesOf(detail.latitude, detail.longitude)
        if (own != null) {
            _state.update { it.copy(coordinates = Loadable.Success(own)) }
            return
        }
        val resolved =
            try {
                val location = client.interventionLocation(detail.id)
                InterventionMaps.coordinatesOf(location.latitude, location.longitude)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                null
            }
        _state.update { it.copy(coordinates = Loadable.Success(resolved)) }
    }

    private suspend fun loadTileAccess() {
        val access =
            try {
                client.tileAccess()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                null
            }
        _state.update { it.copy(tileAccess = access) }
    }
}
