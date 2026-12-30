package lu.osc.oscar.domain

data class Coordinates(
    val lat: Double,
    val lon: Double,
)

/**
 * Port of `mobile/src/lib/intervention-maps.ts`. The HTTP fallback
 * (`GET /api/alarms/{id}/location`) lives in the ViewModel; geocoding never
 * happens on the device — intervention addresses are incident data.
 */
object InterventionMaps {
    fun coordinatesOf(
        latitude: Double?,
        longitude: Double?,
    ): Coordinates? = if (latitude != null && longitude != null) Coordinates(latitude, longitude) else null

    fun externalMapUrl(
        lat: Double,
        lon: Double,
    ): String = "https://www.openstreetmap.org/?mlat=$lat&mlon=$lon#map=17/$lat/$lon"
}
