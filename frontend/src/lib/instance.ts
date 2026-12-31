import { useQuery } from '@tanstack/react-query';
import { authFetch } from '@/lib/auth';
import { apiUrl } from '@/lib/calendar-feed';

/** The published demo login, present only on a server run as a public demo. */
export interface DemoInfo {
  loginEmail: string;
  loginCode: string;
  /** Local time (Europe/Luxembourg) of the nightly reset, "HH:MM". */
  resetsAt: string;
}

/** `GET /api/public/instance` (backend `handlers/instance.rs`). */
export interface InstanceInfo {
  id: string;
  /** Origin of this web app as the backend knows it (`FRONTEND_URL`); absent on older backends. */
  webUrl?: string;
  name: string;
  privacyUrl: string;
  imprintUrl: string;
  demo?: DemoInfo;
}

/** The 403 text a demo server answers for routes it switches off. */
export const DEMO_GUARD_MESSAGE = 'In der Demo deaktiviert';

/**
 * For API helpers that map 403 to their own text: the guard's message when that is what the
 * backend answered, else `null`. Reads a clone, so the caller can still read the body.
 */
export async function demoGuardMessage(res: Response): Promise<string | null> {
  if (res.status !== 403) return null;
  const body = (await res.clone().json().catch(() => ({}))) as { error?: unknown };
  return body.error === DEMO_GUARD_MESSAGE ? DEMO_GUARD_MESSAGE : null;
}

export const instanceKeys = {
  info: ['instance'] as const,
};

export async function fetchInstanceInfo(): Promise<InstanceInfo> {
  const res = await fetch(apiUrl('/api/public/instance'));
  if (!res.ok) throw new Error('Instanzinformationen konnten nicht geladen werden');
  return res.json() as Promise<InstanceInfo>;
}

/** Instance identity; fixed for the life of the page, so fetched once. */
export function useInstance() {
  return useQuery({
    queryKey: instanceKeys.info,
    queryFn: fetchInstanceInfo,
    staleTime: Infinity,
    retry: 1,
  });
}

export interface DemoAlarmResponse {
  alarmId: string;
  keyword: string;
}

/** `POST /api/demo/alarm`: fires a synthetic alarm through the real ingest pipeline. */
export async function triggerDemoAlarm(): Promise<DemoAlarmResponse> {
  const res = await authFetch('/api/demo/alarm', { method: 'POST' });
  if (!res.ok) {
    if (res.status === 429) throw new Error('Bitte kurz warten');
    if (res.status === 404) throw new Error('Diese Instanz ist keine Demo');
    const body = (await res.json().catch(() => ({}))) as { error?: string };
    throw new Error(body.error ?? 'Demo-Alarm konnte nicht ausgelöst werden');
  }
  return res.json() as Promise<DemoAlarmResponse>;
}
