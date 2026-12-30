import Foundation

struct Coordinate: Equatable, Sendable {
    let latitude: Double
    let longitude: Double
}

/// Port of `mobile/src/lib/intervention-maps.ts`.
///
/// Geocoding runs on the backend (`GET /api/alarms/{id}/location`), never here:
/// intervention addresses are incident data and must not be sent to a third-party
/// geocoder from the user's device. The network fallback lives in
/// `InterventionDetailModel`; this file is the pure part.
enum InterventionMaps {
    /// Degrees of latitude shown around the pin, per map style.
    static let streetSpanDegrees = 0.008
    static let aerialSpanDegrees = 0.004

    static func coordinate(latitude: Double?, longitude: Double?) -> Coordinate? {
        guard let latitude, let longitude else { return nil }
        return Coordinate(latitude: latitude, longitude: longitude)
    }

    /// OpenStreetMap link with a marker, zoom 17 — `externalMapUrl`.
    static func externalMapURL(_ coordinate: Coordinate) -> URL? {
        let lat = coordinate.latitude
        let lon = coordinate.longitude
        return URL(string: "https://www.openstreetmap.org/?mlat=\(lat)&mlon=\(lon)#map=17/\(lat)/\(lon)")
    }
}
