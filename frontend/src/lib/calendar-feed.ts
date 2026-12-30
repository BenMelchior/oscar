import { authFetch } from '@/lib/auth';

/**
 * Origin for in-app API calls.
 * - Dev: page origin so Vite's `/api` proxy keeps session cookies same-origin.
 * - Prod: `VITE_API_ORIGIN` when UI and API are on separate hosts (Traefik).
 */
export function getApiOrigin(): string {
  const fromEnv = import.meta.env.VITE_API_ORIGIN as string | undefined;
  const envOrigin = fromEnv?.trim().replace(/\/$/, '') ?? '';

  if (typeof window !== 'undefined') {
    if (import.meta.env.DEV) {
      return window.location.origin;
    }
    if (envOrigin) {
      return envOrigin;
    }
    return window.location.origin;
  }

  return envOrigin;
}

/** Public backend URL for calendar subscription links (external apps, not the Vite proxy). */
export function getPublicApiOrigin(): string {
  const fromEnv = import.meta.env.VITE_API_ORIGIN as string | undefined;
  if (fromEnv && fromEnv.trim().length > 0) {
    return fromEnv.replace(/\/$/, '');
  }
  if (typeof window !== 'undefined') {
    return window.location.origin;
  }
  return '';
}

export function apiUrl(path: string): string {
  const normalizedPath = path.startsWith('/') ? path : `/${path}`;
  return `${getApiOrigin()}${normalizedPath}`;
}

export function buildShiftCalendarUrls(apiOrigin: string, token: string): { httpsUrl: string; webcalUrl: string } {
  const base = apiOrigin.replace(/\/$/, '');
  const q = new URLSearchParams({ token });
  const path = `/api/calendar/shifts.ics?${q.toString()}`;
  const httpsUrl = `${base}${path}`;
  const webcalUrl =
    base.startsWith('https://')
      ? `webcal://${base.slice('https://'.length)}${path}`
      : base.startsWith('http://')
        ? `webcal://${base.slice('http://'.length)}${path}`
        : `webcal://${base}${path}`;
  return { httpsUrl, webcalUrl };
}

export function buildGoogleCalendarSubscribeUrl(httpsUrl: string): string {
  const encoded = encodeURIComponent(httpsUrl);
  return `https://calendar.google.com/calendar/u/0/r/settings/addbyurl?cid=${encoded}`;
}

export type CalendarFeedStatus = {
  configured: boolean;
};

/** The token itself is never re-served by the API; it is shown once at issue time. */
export async function fetchCalendarFeedStatus(): Promise<CalendarFeedStatus> {
  const res = await authFetch('/api/auth/me/calendar-feed');
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    const err = await res.json().catch(() => ({ message: res.statusText }));
    throw new Error((err as { message?: string }).message ?? 'Kalender-Status konnte nicht geladen werden.');
  }
  const data = (await res.json()) as { configured?: boolean };
  return { configured: Boolean(data.configured) };
}

export async function issueCalendarFeedToken(): Promise<string> {
  const res = await authFetch('/api/auth/me/calendar-feed', {
    method: 'POST',
  });
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    const err = (await res.json().catch(() => ({ message: res.statusText }))) as {
      error?: string;
      message?: string;
    };
    throw new Error(err.error ?? err.message ?? 'Kalender-Link konnte nicht erzeugt werden.');
  }
  const data = (await res.json()) as { token?: string };
  if (!data.token) throw new Error('Ungültige Server-Antwort.');
  return data.token;
}

export async function revokeCalendarFeed(): Promise<void> {
  const res = await authFetch('/api/auth/me/calendar-feed', {
    method: 'DELETE',
  });
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    const err = await res.json().catch(() => ({ message: res.statusText }));
    throw new Error((err as { message?: string }).message ?? 'Kalender-Link konnte nicht widerrufen werden.');
  }
}
