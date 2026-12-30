import L from 'leaflet';
import { apiUrl } from '@/lib/calendar-feed';
import { authFetch } from '@/lib/auth';

export type TileSet = 'street' | 'aerial';

/** How the tile request proves who asks: the signed-in session, or a kiosk board's token. */
export type TileAuth = { kind: 'session' } | { kind: 'kiosk'; token: string };

class ProxiedTileLayer extends L.TileLayer {
  private readonly tileSet: TileSet;
  private readonly tileAuth: TileAuth;

  constructor(tileSet: TileSet, tileAuth: TileAuth, options: L.TileLayerOptions) {
    super('', options);
    this.tileSet = tileSet;
    this.tileAuth = tileAuth;
  }

  createTile(coords: L.Coords, done: L.DoneCallback): HTMLElement {
    const tile = document.createElement('img');
    tile.alt = '';
    tile.setAttribute('role', 'presentation');
    const { z, x, y } = coords;
    const load = async () => {
      let res: Response;
      if (this.tileAuth.kind === 'kiosk') {
        res = await fetch(apiUrl(`/api/public/kiosk/tiles/${this.tileSet}/${z}/${x}/${y}`), {
          headers: { Authorization: `Bearer ${this.tileAuth.token}` },
        });
      } else {
        res = await authFetch(`/api/tiles/${this.tileSet}/${z}/${x}/${y}`);
      }
      if (!res.ok) throw new Error(`tile ${res.status}`);
      const url = URL.createObjectURL(await res.blob());
      tile.onload = () => {
        URL.revokeObjectURL(url);
        done(undefined, tile);
      };
      tile.src = url;
    };
    load().catch((error: unknown) => done(error instanceof Error ? error : new Error('tile'), tile));
    return tile;
  }
}

/**
 * Leaflet layer that loads tiles through the backend instead of from OpenStreetMap or
 * geoportail.lu, so the tile providers never see a user's IP address with an incident's location.
 */
export function proxiedTileLayer(
  tileSet: TileSet,
  tileAuth: TileAuth,
  options: L.TileLayerOptions
): L.TileLayer {
  return new ProxiedTileLayer(tileSet, tileAuth, options);
}
