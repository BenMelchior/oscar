import { useEffect, useRef, useState } from 'react';
import L from 'leaflet';
import 'leaflet/dist/leaflet.css';
import { ExternalLink, Loader2, MapPin } from 'lucide-react';

import type { LastInterventionSummary } from '@/lib/api';
import {
  externalMapUrl,
  resolveInterventionCoordinates,
} from '@/lib/intervention-maps';
import { proxiedTileLayer } from '@/lib/proxied-tiles';
import { cn } from '@/lib/utils';
import { Button } from '@/components/ui/button';

const OSM_ATTRIBUTION = '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>';
const ORTHO_ATTRIBUTION =
  'Orthophoto &copy; <a href="https://geoportail.lu">ACT / geoportail.lu</a> (CC0)';
type MapKind = 'street' | 'aerial';

function tileConfig(kind: MapKind) {
  if (kind === 'street') {
    return {
      attribution: OSM_ATTRIBUTION,
      zoom: 16,
      maxZoom: 19,
    };
  }
  return {
    attribution: ORTHO_ATTRIBUTION,
    zoom: 18,
    maxZoom: 19,
  };
}

function AlarmMap({
  lat,
  lon,
  kind,
  label,
}: {
  lat: number;
  lon: number;
  kind: MapKind;
  label: string;
}) {
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const { attribution, zoom, maxZoom } = tileConfig(kind);
    const map = L.map(el, {
      center: [lat, lon],
      zoom,
      scrollWheelZoom: true,
      attributionControl: true,
    });

    proxiedTileLayer(kind, { kind: 'session' }, { attribution, maxZoom }).addTo(map);
    L.circleMarker([lat, lon], {
      radius: 14,
      color: '#dc2626',
      weight: 4,
      fillColor: '#ef4444',
      fillOpacity: 0.92,
    }).addTo(map);

    const t = window.setTimeout(() => map.invalidateSize(), 0);
    return () => {
      window.clearTimeout(t);
      map.remove();
    };
  }, [lat, lon, kind]);

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border border-border bg-muted/20">
      <div className="border-b border-border bg-muted/40 px-4 py-3 text-sm font-semibold text-muted-foreground">
        {label}
      </div>
      <div
        ref={containerRef}
        className="aspect-[4/3] min-h-[320px] w-full sm:min-h-[380px] lg:min-h-[440px]"
      />
    </div>
  );
}

export function InterventionAlarmMaps({
  intervention,
  detailsExpired = false,
  className,
}: {
  intervention: LastInterventionSummary;
  /** The incident's details were removed after the retention period: say so instead of "no data". */
  detailsExpired?: boolean;
  className?: string;
}) {
  const [coords, setCoords] = useState<{ lat: number; lon: number } | null>(null);
  const [loading, setLoading] = useState(true);
  const [activeMap, setActiveMap] = useState<MapKind>('street');

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    void resolveInterventionCoordinates(intervention).then((result) => {
      if (cancelled) return;
      setCoords(result);
      setLoading(false);
    });
    return () => {
      cancelled = true;
    };
  }, [intervention]);

  if (loading) {
    return (
      <div
        className={cn(
          'flex aspect-[4/3] min-h-[320px] items-center justify-center gap-3 rounded-2xl border border-dashed border-border bg-muted/20 sm:min-h-[380px] lg:min-h-[440px]',
          className
        )}
      >
        <Loader2 className="h-7 w-7 animate-spin text-muted-foreground" />
        <span className="text-base text-muted-foreground">Karte wird geladen…</span>
      </div>
    );
  }

  if (!coords) {
    return (
      <div
        className={cn(
          'flex aspect-[4/3] min-h-[280px] flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-border bg-muted/20 px-6 text-center sm:min-h-[320px]',
          className
        )}
      >
        <MapPin className="h-12 w-12 text-muted-foreground/60" />
        <p className="text-base text-muted-foreground">
          {detailsExpired
            ? 'Standortdaten wurden nach Ablauf der Aufbewahrungsfrist gelöscht.'
            : 'Keine Kartendaten für diesen Einsatzort verfügbar.'}
        </p>
      </div>
    );
  }

  const mapUrl = externalMapUrl(coords.lat, coords.lon);

  return (
    <div className={cn('space-y-4', className)}>
      <div className="flex items-center justify-between gap-3">
        <h3 className="text-lg font-semibold text-foreground">Einsatzort</h3>
        <Button variant="outline" asChild className="h-10 gap-2 px-4 text-sm">
          <a href={mapUrl} target="_blank" rel="noopener noreferrer">
            In Karte öffnen
            <ExternalLink className="h-4 w-4" />
          </a>
        </Button>
      </div>

      <div className="flex gap-1.5 rounded-xl border border-border bg-muted/30 p-1.5 md:hidden">
        {(['street', 'aerial'] as const).map((kind) => (
          <button
            key={kind}
            type="button"
            onClick={() => setActiveMap(kind)}
            className={cn(
              'flex-1 rounded-lg px-4 py-2.5 text-sm font-semibold transition-colors',
              activeMap === kind
                ? 'bg-background text-foreground shadow-sm'
                : 'text-muted-foreground hover:text-foreground'
            )}
          >
            {kind === 'street' ? 'Straße' : 'Luftbild'}
          </button>
        ))}
      </div>

      <div className="md:hidden">
        <AlarmMap
          lat={coords.lat}
          lon={coords.lon}
          kind={activeMap}
          label={activeMap === 'street' ? 'Straßenkarte' : 'Luftbild'}
        />
      </div>

      <div className="hidden gap-4 md:grid md:grid-cols-2">
        <AlarmMap lat={coords.lat} lon={coords.lon} kind="street" label="Straßenkarte" />
        <AlarmMap lat={coords.lat} lon={coords.lon} kind="aerial" label="Luftbild" />
      </div>
    </div>
  );
}
