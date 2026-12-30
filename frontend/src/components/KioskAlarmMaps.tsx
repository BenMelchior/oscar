import { useEffect, useRef, useState } from 'react';
import L from 'leaflet';
import 'leaflet/dist/leaflet.css';
import type { LastInterventionSummary } from '@/lib/api';
import { proxiedTileLayer } from '@/lib/proxied-tiles';
import { cn } from '@/lib/utils';

const OSM_ATTRIBUTION = '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>';
const ORTHO_ATTRIBUTION =
  'Orthophoto &copy; <a href="https://geoportail.lu">ACT / geoportail.lu</a> (CC0)';

const STREET_ZOOM = 16;
const AERIAL_ZOOM = 19;


type MapKind = 'street' | 'aerial';

/**
 * Kiosk displays are unattended and poll constantly, so they never geocode:
 * the backend resolves the position when it serves `/api/public/kiosk/alarm`
 * and caches it on the alarm row. Here we only read what the payload carries.
 */
function resolveCoordinates(
  intervention: LastInterventionSummary
): { lat: number; lon: number } | null {
  if (intervention.latitude != null && intervention.longitude != null) {
    return { lat: intervention.latitude, lon: intervention.longitude };
  }
  return null;
}

function tileConfig(kind: MapKind) {
  if (kind === 'street') {
    return {
      attribution: OSM_ATTRIBUTION,
      zoom: STREET_ZOOM,
      maxZoom: 19,
    };
  }
  return {
    attribution: ORTHO_ATTRIBUTION,
    zoom: AERIAL_ZOOM,
    maxZoom: 19,
  };
}

function AlarmMapTile({
  lat,
  lon,
  kind,
  kioskToken,
}: {
  lat: number;
  lon: number;
  kind: MapKind;
  kioskToken: string;
}) {
  const containerRef = useRef<HTMLDivElement>(null);
  const mapRef = useRef<L.Map | null>(null);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const { attribution, zoom, maxZoom } = tileConfig(kind);
    const map = L.map(el, {
      center: [lat, lon],
      zoom,
      zoomControl: false,
      dragging: false,
      scrollWheelZoom: false,
      doubleClickZoom: false,
      boxZoom: false,
      keyboard: false,
      touchZoom: false,
      attributionControl: true,
    });

    proxiedTileLayer(kind, { kind: 'kiosk', token: kioskToken }, { attribution, maxZoom }).addTo(map);

    L.circleMarker([lat, lon], {
      radius: kind === 'street' ? 9 : 12,
      color: '#dc2626',
      weight: 3,
      fillColor: '#ef4444',
      fillOpacity: 0.9,
    }).addTo(map);

    mapRef.current = map;
    const t = window.setTimeout(() => map.invalidateSize(), 0);

    return () => {
      window.clearTimeout(t);
      map.remove();
      mapRef.current = null;
    };
  }, [lat, lon, kind, kioskToken]);

  return (
    <div className="min-h-0 min-w-0 overflow-hidden" style={{ flex: kind === 'street' ? '6 1 0%' : '4 1 0%' }}>
      <div ref={containerRef} className="h-full w-full min-h-0" />
    </div>
  );
}

export function KioskAlarmMaps({
  intervention,
  kioskToken,
  className,
}: {
  intervention: LastInterventionSummary;
  kioskToken: string;
  className?: string;
}) {
  const [coords, setCoords] = useState<{ lat: number; lon: number } | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    setCoords(resolveCoordinates(intervention));
    setLoading(false);
  }, [intervention]);

  if (loading) {
    return (
      <div className={cn('text-sm text-foreground', className)}>Karte wird geladen …</div>
    );
  }

  if (!coords) {
    return (
      <div className={cn('text-sm text-foreground', className)}>
        Keine Kartendaten für diesen Einsatzort verfügbar.
      </div>
    );
  }

  return (
    <div className={cn('flex min-h-0 flex-1 flex-col gap-0', className)}>
      <AlarmMapTile lat={coords.lat} lon={coords.lon} kind="street" kioskToken={kioskToken} />
      <AlarmMapTile lat={coords.lat} lon={coords.lon} kind="aerial" kioskToken={kioskToken} />
    </div>
  );
}
