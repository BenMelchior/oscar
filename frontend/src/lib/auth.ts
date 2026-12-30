import { apiUrl } from '@/lib/calendar-feed';
import {
  parseOverviewDashboardWidgets,
  type OverviewDashboardWidget,
} from '@/lib/overview-dashboard';

// Session tokens live in HttpOnly cookies set by the backend (F1) — they are
// intentionally unreadable from JS. localStorage only keeps a non-secret
// "logged in" marker so the router can guard routes synchronously.
const AUTH_FLAG_KEY = 'oscar_authed';
const PENDING_VERIFY_EMAIL_KEY = 'oscar_pending_verify_email';

let sessionValid: boolean | null = null;

// Pre-cookie storage keys. Read once to migrate existing sessions, then removed.
const LEGACY_ACCESS_TOKEN_KEY = 'fdis_token';
const LEGACY_REFRESH_TOKEN_KEY = 'fdis_refresh_token';

export interface ActiveMemberInternshipSummary {
  id: string;
  internshipId: string;
  internshipName: string;
}

export type OverviewCalendarWindowMode = 'days' | 'events';

export interface UserOverviewCalendarPreferences {
  overviewCalendarWindowMode: OverviewCalendarWindowMode;
  overviewCalendarWindowDays: number;
  overviewCalendarWindowEvents: number;
}

export type PatchMyPreferencesBody = {
  overviewDashboardWidgets?: OverviewDashboardWidget[];
  overviewCalendarWindowMode?: OverviewCalendarWindowMode;
  overviewCalendarWindowDays?: number;
  overviewCalendarWindowEvents?: number;
  recentInterventionsHours?: number;
  overviewCurrentShiftExpanded?: boolean;
  overviewRostersExpanded?: boolean;
};

export interface User {
  id: string;
  name: string;
  email: string | null;
  handle: string;
  isActive: boolean;
  roles: string[];
  permissions: string[];
  entityNames: string[];
  hasAvatar: boolean;
  activeMemberInternship?: ActiveMemberInternshipSummary | null;
  overviewCalendarWindowMode: OverviewCalendarWindowMode;
  overviewCalendarWindowDays: number;
  overviewCalendarWindowEvents: number;
  overviewDashboardWidgets: OverviewDashboardWidget[];
  recentInterventionsHours: number;
  /** Frozen: no client reads it since the current-shift card is always expanded. */
  overviewCurrentShiftExpanded?: boolean;
  /** Mobile only: start every row of the overview's Dienstpläne card expanded. */
  overviewRostersExpanded?: boolean;
}

export interface AuthResponse {
  token: string;
  refreshToken: string;
  user: User;
}

export function markAuthenticated(): void {
  localStorage.setItem(AUTH_FLAG_KEY, '1');
  // Tokens now live in HttpOnly cookies; drop any pre-cookie copies.
  localStorage.removeItem(LEGACY_ACCESS_TOKEN_KEY);
  localStorage.removeItem(LEGACY_REFRESH_TOKEN_KEY);
}

export function clearAuthState(): void {
  localStorage.removeItem(AUTH_FLAG_KEY);
  localStorage.removeItem(LEGACY_ACCESS_TOKEN_KEY);
  localStorage.removeItem(LEGACY_REFRESH_TOKEN_KEY);
  sessionValid = null;
}

export function setPendingVerifyEmail(email: string): void {
  sessionStorage.setItem(PENDING_VERIFY_EMAIL_KEY, normalizeEmail(email));
}

export function getPendingVerifyEmail(): string | undefined {
  return sessionStorage.getItem(PENDING_VERIFY_EMAIL_KEY) ?? undefined;
}

export function clearPendingVerifyEmail(): void {
  sessionStorage.removeItem(PENDING_VERIFY_EMAIL_KEY);
}

/** Confirms the HttpOnly session cookie is still valid (F7). */
export async function validateSession(): Promise<boolean> {
  if (!isAuthenticated()) {
    sessionValid = false;
    return false;
  }
  if (sessionValid === true) {
    return true;
  }

  try {
    const res = await authFetch('/api/auth/me');
    if (!res.ok) {
      clearAuthState();
      return false;
    }
    markAuthenticated();
    sessionValid = true;
    return true;
  } catch {
    clearAuthState();
    return false;
  }
}

export function isAuthenticated(): boolean {
  // Legacy tokens count as "logged in" so existing sessions survive the
  // cookie migration (the first authFetch converts them to cookies).
  return (
    localStorage.getItem(AUTH_FLAG_KEY) === '1' ||
    !!localStorage.getItem(LEGACY_REFRESH_TOKEN_KEY) ||
    !!localStorage.getItem(LEGACY_ACCESS_TOKEN_KEY)
  );
}

function parseUserFromMePayload(data: Record<string, unknown>): User {
  const rawActive = data.activeMemberInternship ?? data.active_member_internship;
  let activeMemberInternship: ActiveMemberInternshipSummary | null = null;
  if (rawActive && typeof rawActive === 'object' && rawActive !== null) {
    const a = rawActive as Record<string, unknown>;
    const id = a.id != null ? String(a.id) : '';
    const internshipId =
      a.internshipId != null ? String(a.internshipId) : a.internship_id != null ? String(a.internship_id) : '';
    const internshipName =
      (a.internshipName as string) ?? (a.internship_name as string) ?? '';
    if (id && internshipId) {
      activeMemberInternship = { id, internshipId, internshipName };
    }
  }
  const windowModeRaw = data.overviewCalendarWindowMode ?? data.overview_calendar_window_mode ?? 'days';
  return {
    id: data.id as string,
    name: data.name as string,
    email: (data.email as string | null | undefined) ?? null,
    handle: data.handle as string,
    isActive: (data.isActive as boolean | undefined) ?? (data.is_active as boolean | undefined) ?? false,
    roles: (data.roles as string[]) ?? [],
    permissions: (data.permissions as string[]) ?? [],
    entityNames: (data.entityNames as string[]) ?? (data.entity_names as string[]) ?? [],
    hasAvatar: (data.hasAvatar as boolean | undefined) ?? (data.has_avatar as boolean | undefined) ?? false,
    activeMemberInternship,
    overviewCalendarWindowMode:
      String(windowModeRaw).toLowerCase() === 'events' ? 'events' : 'days',
    overviewCalendarWindowDays: Number(
      data.overviewCalendarWindowDays ?? data.overview_calendar_window_days ?? 7
    ),
    overviewCalendarWindowEvents: Number(
      data.overviewCalendarWindowEvents ?? data.overview_calendar_window_events ?? 20
    ),
    overviewDashboardWidgets: parseOverviewDashboardWidgets(
      data.overviewDashboardWidgets ?? data.overview_dashboard_widgets
    ),
    recentInterventionsHours: Number(
      data.recentInterventionsHours ?? data.recent_interventions_hours ?? 2
    ),
    overviewCurrentShiftExpanded: Boolean(
      data.overviewCurrentShiftExpanded ?? data.overview_current_shift_expanded ?? false
    ),
    overviewRostersExpanded: Boolean(
      data.overviewRostersExpanded ?? data.overview_rosters_expanded ?? false
    ),
  };
}

export async function patchMyPreferences(body: PatchMyPreferencesBody): Promise<User> {
  const res = await authFetch('/api/auth/me/preferences', {
    method: 'PATCH',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
  if (!res.ok) {
    const errBody = (await res.json().catch(() => ({}))) as { error?: string; message?: string };
    throw new Error(
      errBody.error ??
        errBody.message ??
        res.statusText ??
        'Einstellungen konnten nicht gespeichert werden'
    );
  }
  const data = (await res.json()) as Record<string, unknown>;
  return parseUserFromMePayload(data);
}

export async function updateMyOverviewCalendarPreferences(
  prefs: UserOverviewCalendarPreferences
): Promise<User> {
  return patchMyPreferences({
    overviewCalendarWindowMode: prefs.overviewCalendarWindowMode,
    overviewCalendarWindowDays: prefs.overviewCalendarWindowDays,
    overviewCalendarWindowEvents: prefs.overviewCalendarWindowEvents,
  });
}

export function normalizeEmail(email: string): string {
  return email.trim().toLowerCase();
}

export async function login(email: string): Promise<{ message: string }> {
  const res = await fetch(apiUrl('/api/auth/login'), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ email: normalizeEmail(email) }),
  });
  if (!res.ok) {
    const err = await res.json().catch(() => ({ message: res.statusText }));
    throw new Error(err.error ?? err.message ?? 'Login failed');
  }
  return res.json();
}

export async function verifyWithToken(token: string): Promise<AuthResponse> {
  const res = await fetch(apiUrl('/api/auth/verify'), {
    method: 'POST',
    credentials: 'include',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ token }),
  });
  if (!res.ok) {
    const err = await res.json().catch(() => ({ message: res.statusText }));
    throw new Error(err.error ?? err.message ?? 'Verification failed');
  }
  return res.json();
}

export async function verifyWithCode(email: string, code: string): Promise<AuthResponse> {
  const res = await fetch(apiUrl('/api/auth/verify'), {
    method: 'POST',
    credentials: 'include',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ email: normalizeEmail(email), code }),
  });
  if (!res.ok) {
    const err = await res.json().catch(() => ({ message: res.statusText }));
    throw new Error(err.error ?? err.message ?? 'Verification failed');
  }
  return res.json();
}

let refreshInFlight: Promise<boolean> | null = null;

/**
 * Rotates the session via the HttpOnly refresh cookie. A legacy refresh token
 * from localStorage (pre-cookie sessions) is sent once in the body; on success
 * the backend sets cookies and the localStorage copy is deleted.
 */
async function refreshSession(): Promise<boolean> {
  const legacyRefreshToken = localStorage.getItem(LEGACY_REFRESH_TOKEN_KEY);

  const res = await fetch(apiUrl('/api/auth/refresh'), {
    method: 'POST',
    credentials: 'include',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(legacyRefreshToken ? { refreshToken: legacyRefreshToken } : {}),
  });
  if (!res.ok) {
    clearAuthState();
    return false;
  }

  markAuthenticated();
  return true;
}

export async function authFetch(input: string, init?: RequestInit): Promise<Response> {
  const doRequest = () => {
    // First request after the cookie migration: an old session may still hold
    // a valid legacy access token but no cookie yet.
    const legacyAccessToken = localStorage.getItem(LEGACY_ACCESS_TOKEN_KEY);
    const headers = new Headers(init?.headers);
    if (legacyAccessToken) {
      headers.set('Authorization', `Bearer ${legacyAccessToken}`);
    }
    return fetch(apiUrl(input), {
      ...init,
      credentials: 'include',
      headers,
    });
  };

  let res = await doRequest();
  if (res.status !== 401) return res;

  if (!refreshInFlight) {
    refreshInFlight = refreshSession().finally(() => {
      refreshInFlight = null;
    });
  }
  const refreshed = await refreshInFlight;
  if (!refreshed) return res;

  res = await doRequest();
  return res;
}

export async function fetchMe(): Promise<User> {
  const res = await authFetch('/api/auth/me');
  if (!res.ok) {
    clearAuthState();
    window.location.replace('/auth/login');
    const msg =
      res.status === 401
        ? 'Session expired'
        : ((await res.json().catch(() => ({}))) as { message?: string }).message ??
          res.statusText ??
          'Failed to fetch user';
    throw new Error(msg);
  }
  const data = (await res.json()) as Record<string, unknown>;
  return parseUserFromMePayload(data);
}

export async function confirmEmailChange(token: string): Promise<void> {
  const res = await fetch(apiUrl('/api/auth/confirm-email'), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ token }),
  });
  if (!res.ok) {
    throw new Error('Der Bestätigungslink ist ungültig oder abgelaufen.');
  }
}

export async function updateMyEmail(
  email: string
): Promise<{ user: User; sessionRevoked: boolean; message: string | null }> {
  const res = await authFetch('/api/auth/me', {
    method: 'PATCH',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({ email }),
  });
  if (!res.ok) {
    const body = (await res.json().catch(() => ({}))) as { error?: string; message?: string };
    throw new Error(body.error ?? body.message ?? res.statusText ?? 'E-Mail konnte nicht gespeichert werden');
  }
  const data = (await res.json()) as Record<string, unknown>;
  const sessionRevoked = data.sessionRevoked === true;
  const userPayload =
    data.user && typeof data.user === 'object'
      ? (data.user as Record<string, unknown>)
      : data;
  const user = parseUserFromMePayload(userPayload);
  if (sessionRevoked) {
    clearAuthState();
  }
  const message = typeof data.message === 'string' ? data.message : null;
  return { user, sessionRevoked, message };
}

export async function uploadMyAvatar(file: File): Promise<void> {
  const fd = new FormData();
  fd.append('file', file);
  const res = await authFetch('/api/auth/me/avatar', {
    method: 'POST',
    body: fd,
  });
  if (!res.ok) {
    const body = (await res.json().catch(() => ({}))) as { error?: string; message?: string };
    throw new Error(body.error ?? body.message ?? res.statusText ?? 'Upload fehlgeschlagen');
  }
}

export async function deleteMyAvatar(): Promise<void> {
  const res = await authFetch('/api/auth/me/avatar', {
    method: 'DELETE',
  });
  if (!res.ok) {
    const body = (await res.json().catch(() => ({}))) as { error?: string; message?: string };
    throw new Error(body.error ?? body.message ?? res.statusText ?? 'Profilbild konnte nicht entfernt werden');
  }
}

/** Returns null if no avatar (404). */
export async function fetchMyAvatarBlob(): Promise<Blob | null> {
  const res = await authFetch('/api/auth/me/avatar');
  if (res.status === 404) return null;
  if (!res.ok) {
    const body = (await res.json().catch(() => ({}))) as { error?: string; message?: string };
    throw new Error(body.error ?? body.message ?? res.statusText ?? 'Profilbild konnte nicht geladen werden');
  }
  return res.blob();
}

export async function logout(): Promise<void> {
  try {
    // authFetch refreshes an expired session first, so the server-side
    // revocation (refresh tokens + JWT denylist + cookie clearing) happens
    // even when the current access token is already stale.
    await authFetch('/api/auth/logout', { method: 'POST' });
  } catch {
    // Ignore network/auth errors on logout; local cleanup still runs.
  }
  clearAuthState();
}

/**
 * Permanently deletes the signed-in member's own account (`DELETE /api/auth/me`). The server
 * ends every session and clears the cookies; local state is dropped here on success only, so a
 * refused deletion (e.g. the last administrator) leaves the session untouched.
 */
export async function deleteMyAccount(): Promise<void> {
  const res = await authFetch('/api/auth/me', { method: 'DELETE' });
  if (!res.ok) {
    const body = (await res.json().catch(() => ({}))) as { error?: string; message?: string };
    throw new Error(body.error ?? body.message ?? 'Konto konnte nicht gelöscht werden');
  }
  clearAuthState();
}

export type TestPushNotificationResult = {
  deviceCount: number;
  sentCount: number;
};

export async function sendTestPushNotification(): Promise<TestPushNotificationResult> {
  const res = await authFetch('/api/auth/me/push-token/test', { method: 'POST' });
  if (!res.ok) {
    const body = (await res.json().catch(() => ({}))) as { error?: string; message?: string };
    throw new Error(body.error ?? body.message ?? 'Testbenachrichtigung konnte nicht gesendet werden');
  }
  const data = (await res.json()) as {
    deviceCount?: number;
    device_count?: number;
    sentCount?: number;
    sent_count?: number;
  };
  return {
    deviceCount: Number(data.deviceCount ?? data.device_count ?? 0),
    sentCount: Number(data.sentCount ?? data.sent_count ?? 0),
  };
}

export const SUBSCRIBE_INTERVENTIONS_PERMISSION = 'alarms:subscribe_interventions';

export type UnitInterventionNotificationSubscription = {
  unitId: string;
  unitName: string;
  vehicleName: string | null;
  pushEnabled: boolean;
  frontendEnabled: boolean;
};

export type InterventionNotificationSettings = {
  primaryEntityName: string | null;
  units: UnitInterventionNotificationSubscription[];
};

export async function fetchInterventionNotificationSettings(): Promise<InterventionNotificationSettings> {
  const res = await authFetch('/api/auth/me/intervention-notifications');
  if (!res.ok) {
    const body = (await res.json().catch(() => ({}))) as { error?: string; message?: string };
    throw new Error(body.error ?? body.message ?? 'Benachrichtigungseinstellungen konnten nicht geladen werden');
  }
  return res.json() as Promise<InterventionNotificationSettings>;
}

export async function updateInterventionNotificationSettings(
  subscriptions: Pick<
    UnitInterventionNotificationSubscription,
    'unitId' | 'pushEnabled' | 'frontendEnabled'
  >[],
): Promise<InterventionNotificationSettings> {
  const res = await authFetch('/api/auth/me/intervention-notifications', {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ subscriptions }),
  });
  if (!res.ok) {
    const body = (await res.json().catch(() => ({}))) as { error?: string; message?: string };
    throw new Error(body.error ?? body.message ?? 'Benachrichtigungseinstellungen konnten nicht gespeichert werden');
  }
  return res.json() as Promise<InterventionNotificationSettings>;
}

/**
 * Everything the server stores about the signed-in user (`GET /api/auth/me/export`), saved as
 * a JSON file. The data goes straight into the download and is not kept in memory or storage.
 */
export async function downloadMyData(): Promise<void> {
  const res = await authFetch('/api/auth/me/export');
  if (res.status === 429) {
    throw new Error('Zu viele Anfragen. Bitte in einer Minute erneut versuchen.');
  }
  if (!res.ok) {
    throw new Error('Datenexport fehlgeschlagen.');
  }
  const url = URL.createObjectURL(await res.blob());
  const link = document.createElement('a');
  link.href = url;
  link.download = 'oscar-meine-daten.json';
  document.body.appendChild(link);
  link.click();
  link.remove();
  URL.revokeObjectURL(url);
}

export interface OwnAuditLogEntry {
  id: string;
  action: string;
  resourceType: string | null;
  ipAddress: string | null;
  createdAt: string;
}

export interface OwnAuditLogPage {
  items: OwnAuditLogEntry[];
  total: number;
}

export async function fetchMyAuditLog(limit: number, offset: number): Promise<OwnAuditLogPage> {
  const res = await authFetch(`/api/auth/me/audit-log?limit=${limit}&offset=${offset}`);
  if (!res.ok) {
    throw new Error('Aktivitätsprotokoll konnte nicht geladen werden.');
  }
  return (await res.json()) as OwnAuditLogPage;
}
