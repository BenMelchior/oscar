import { authFetch } from '@/lib/auth';

/** Minimum an intervention must expose for its position to be resolvable. */
export interface InterventionLocation {
  id: string;
  latitude: number | null;
  longitude: number | null;
}

/**
 * Resolve an intervention's map position.
 *
 * Geocoding runs on the backend (`GET /api/alarms/:id/location`), never here:
 * intervention addresses are incident data and must not be sent to a third-party
 * geocoder from the user's browser. The backend caches the result on the alarm,
 * so this is a cheap lookup after the first call.
 */
export async function resolveInterventionCoordinates(
  intervention: InterventionLocation
): Promise<{ lat: number; lon: number } | null> {
  if (intervention.latitude != null && intervention.longitude != null) {
    return { lat: intervention.latitude, lon: intervention.longitude };
  }

  try {
    const res = await authFetch(`/api/alarms/${intervention.id}/location`);
    if (!res.ok) return null;
    const data = (await res.json()) as { latitude?: number | null; longitude?: number | null };
    if (data.latitude == null || data.longitude == null) return null;
    return { lat: data.latitude, lon: data.longitude };
  } catch {
    return null;
  }
}

export function externalMapUrl(lat: number, lon: number): string {
  return `https://www.openstreetmap.org/?mlat=${lat}&mlon=${lon}#map=17/${lat}/${lon}`;
}
