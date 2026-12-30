import MapKit
import SwiftUI

/// The alarm position on a map whose tiles come through the backend, with a Straße / Luftbild switch and an
/// "In Karte öffnen" link — `InterventionAlarmMap.tsx`.
struct InterventionMapView: View {
    enum MapKind: String, CaseIterable, Identifiable {
        case street
        case aerial

        var id: String {
            rawValue
        }

        var label: String {
            switch self {
            case .street: "Straße"
            case .aerial: "Luftbild"
            }
        }
    }

    let state: Loadable<Coordinate?>

    /// The incident's details were removed after the retention period: say so instead of "no data".
    var detailsExpired = false
    @Environment(\.apiClient) private var client
    @State private var kind: MapKind = .street

    var body: some View {
        switch state {
        case .idle, .loading:
            placeholder {
                ProgressView()
                Text("Karte wird geladen…")
            }
        case .failed, .loaded(nil):
            placeholder {
                Image(systemName: "mappin.and.ellipse").font(.system(size: 36))
                Text(
                    detailsExpired
                        ? "Standortdaten wurden nach Ablauf der Aufbewahrungsfrist gelöscht."
                        : "Keine Kartendaten für diesen Einsatzort verfügbar."
                )
            }
        case let .loaded(.some(coordinate)):
            map(coordinate)
        }
    }

    private func placeholder<Content: View>(@ViewBuilder content: () -> Content) -> some View {
        VStack(spacing: 8) {
            content()
        }
        .font(.subheadline)
        .foregroundStyle(.secondary)
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity, minHeight: 280)
        .background(Color.brandSurfaceMuted, in: RoundedRectangle(cornerRadius: 12))
        .overlay(
            RoundedRectangle(cornerRadius: 12)
                .strokeBorder(Color.brandBorder, style: StrokeStyle(lineWidth: 1, dash: [6]))
        )
    }

    private func map(_ coordinate: Coordinate) -> some View {
        let center = CLLocationCoordinate2D(latitude: coordinate.latitude, longitude: coordinate.longitude)
        let span = kind == .street ? InterventionMaps.streetSpanDegrees : InterventionMaps.aerialSpanDegrees
        return VStack(alignment: .leading, spacing: 8) {
            HStack {
                SectionHeader(title: "Einsatzort")
                if let url = InterventionMaps.externalMapURL(coordinate) {
                    Link("In Karte öffnen", destination: url)
                        .font(.caption.weight(.semibold))
                        .buttonStyle(.bordered)
                }
            }
            Picker("Kartenart", selection: $kind) {
                ForEach(MapKind.allCases) { kind in
                    Text(kind.label).tag(kind)
                }
            }
            .pickerStyle(.segmented)
            BackendTileMap(center: center, span: span, kind: kind, client: client)
                .frame(height: 280)
                .clipShape(RoundedRectangle(cornerRadius: 12))
                .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Color(.separator)))
        }
    }
}
