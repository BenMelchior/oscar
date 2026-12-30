package lu.osc.oscar.ui.interventions

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import lu.osc.oscar.BuildConfig
import lu.osc.oscar.data.TileAccess
import lu.osc.oscar.domain.Coordinates
import lu.osc.oscar.ui.theme.LocalOscarColors
import org.osmdroid.config.Configuration
import org.osmdroid.tileprovider.tilesource.OnlineTileSourceBase
import org.osmdroid.util.GeoPoint
import org.osmdroid.util.MapTileIndex
import org.osmdroid.views.MapView
import org.osmdroid.views.overlay.Marker
import java.io.File

private const val MAP_ZOOM = 16.0

/** Street tiles from this backend's `/api/tiles/street/{z}/{x}/{y}` (it proxies OpenStreetMap). */
private class BackendTileSource(
    baseUrl: String,
) : OnlineTileSourceBase(
        "OscarStreet",
        0,
        19,
        256,
        ".png",
        arrayOf("$baseUrl/api/tiles/street/"),
        "© OpenStreetMap contributors",
    ) {
    override fun getTileURLString(pMapTileIndex: Long): String =
        getBaseUrl() +
            MapTileIndex.getZoom(pMapTileIndex) + "/" +
            MapTileIndex.getX(pMapTileIndex) + "/" +
            MapTileIndex.getY(pMapTileIndex) + mImageFilenameEnding
}

/**
 * osmdroid street map with a single pin, its tiles loaded through the backend. There is no satellite layer: osmdroid
 * has no free imagery source, so the "Luftbild" toggle is iOS-only (SPEC.md).
 */
@Composable
fun InterventionMap(
    coordinates: Coordinates,
    tiles: TileAccess,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val border = LocalOscarColors.current.border

    val mapView =
        remember(context, tiles) {
            Configuration.getInstance().apply {
                // Tiles reveal incident locations: keep them in the app's cache dir, which is
                // never backed up or transferred, instead of osmdroid's default base path.
                osmdroidBasePath = File(context.cacheDir, "osmdroid")
                osmdroidTileCache = File(osmdroidBasePath, "tiles")
                userAgentValue = BuildConfig.APPLICATION_ID
                // The backend authorizes tile requests like any other API call.
                additionalHttpRequestProperties["Authorization"] = "Bearer ${tiles.token}"
            }
            MapView(context).apply {
                setTileSource(BackendTileSource(tiles.baseUrl))
                setMultiTouchControls(true)
                isTilesScaledToDpi = true
                zoomController.setVisibility(org.osmdroid.views.CustomZoomButtonsController.Visibility.NEVER)
            }
        }
    val marker = remember(mapView) { Marker(mapView).also { mapView.overlays.add(it) } }

    DisposableEffect(lifecycleOwner, mapView) {
        val observer =
            LifecycleEventObserver { _, event ->
                when (event) {
                    Lifecycle.Event.ON_RESUME -> mapView.onResume()
                    Lifecycle.Event.ON_PAUSE -> mapView.onPause()
                    else -> Unit
                }
            }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose {
            lifecycleOwner.lifecycle.removeObserver(observer)
            mapView.onDetach()
        }
    }

    AndroidView(
        factory = { mapView },
        modifier =
            modifier
                .fillMaxWidth()
                .height(280.dp)
                .clip(RoundedCornerShape(12.dp))
                .border(1.dp, border, RoundedCornerShape(12.dp)),
        update = { view ->
            val point = GeoPoint(coordinates.lat, coordinates.lon)
            marker.position = point
            marker.setAnchor(Marker.ANCHOR_CENTER, Marker.ANCHOR_BOTTOM)
            view.controller.setZoom(MAP_ZOOM)
            view.controller.setCenter(point)
            view.invalidate()
        },
    )
}
