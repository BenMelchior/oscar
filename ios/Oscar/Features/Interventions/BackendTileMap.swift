import MapKit
import SwiftUI

/// Map tiles from this server's `/api/tiles/{street|aerial}/{z}/{x}/{y}`, which proxies
/// OpenStreetMap and geoportail.lu. The tile providers then never see the phone's IP address
/// next to an incident's location. `canReplaceMapContent` keeps MapKit from drawing Apple's own
/// base map underneath.
final class BackendTileOverlay: MKTileOverlay {
    private let client: APIClient
    private let kind: String

    init(kind: InterventionMapView.MapKind, client: APIClient) {
        self.client = client
        self.kind = kind.rawValue
        super.init(urlTemplate: nil)
        canReplaceMapContent = true
        tileSize = CGSize(width: 256, height: 256)
        maximumZ = 19
    }

    override func loadTile(at path: MKTileOverlayPath) async throws -> Data {
        try await client.requestData("/api/tiles/\(kind)/\(path.z)/\(path.x)/\(path.y)")
    }
}

/// An `MKMapView` showing the alarm position on [BackendTileOverlay] tiles: zoom only, one pin.
struct BackendTileMap: UIViewRepresentable {
    let center: CLLocationCoordinate2D
    let span: Double
    let kind: InterventionMapView.MapKind
    let client: APIClient

    func makeCoordinator() -> Coordinator {
        Coordinator()
    }

    func makeUIView(context: Context) -> MKMapView {
        let map = MKMapView()
        map.delegate = context.coordinator
        map.isScrollEnabled = false
        map.isRotateEnabled = false
        map.isPitchEnabled = false
        map.showsCompass = false
        let pin = MKPointAnnotation()
        pin.coordinate = center
        pin.title = "Einsatzort"
        map.addAnnotation(pin)
        map.setRegion(
            MKCoordinateRegion(center: center, span: MKCoordinateSpan(latitudeDelta: span, longitudeDelta: span)),
            animated: false
        )
        return map
    }

    func updateUIView(_ map: MKMapView, context: Context) {
        // Only when the tile set changes: any other re-render keeps the user's zoom.
        guard context.coordinator.kind != kind else { return }
        context.coordinator.kind = kind
        let current = map.overlays.compactMap { $0 as? BackendTileOverlay }
        map.removeOverlays(current)
        map.addOverlay(BackendTileOverlay(kind: kind, client: client), level: .aboveLabels)
        map.setRegion(
            MKCoordinateRegion(center: center, span: MKCoordinateSpan(latitudeDelta: span, longitudeDelta: span)),
            animated: false
        )
    }

    final class Coordinator: NSObject, MKMapViewDelegate {
        var kind: InterventionMapView.MapKind?

        func mapView(_: MKMapView, rendererFor overlay: MKOverlay) -> MKOverlayRenderer {
            guard let tiles = overlay as? MKTileOverlay else { return MKOverlayRenderer(overlay: overlay) }
            return MKTileOverlayRenderer(tileOverlay: tiles)
        }
    }
}
