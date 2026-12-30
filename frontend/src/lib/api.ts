import { authFetch } from '@/lib/auth';
import { apiUrl } from '@/lib/calendar-feed';
import type { AlarmResponseCounts, RespondentRole } from '@/lib/alarm-responses-api';

export interface UnitItem {
  id: string;
  name: string;
  entityName: string | null;
  vehicleName: string | null;
  rosterType: string | null;
  currentShiftStatus: string | null;
}

export interface InterventionResource {
  resource: string;
  status: string;
}

export interface InterventionListItem {
  id: string;
  incidentNumber: string;
  alarmDatetime: string | null;
  keyword: string | null;
  description: string | null;
  createdAt: string;
  targetObject: string | null;
  targetStreet: string | null;
  targetLocality: string | null;
  targetMunicipality: string | null;
  resourceCalled: string | null;
  resources: InterventionResource[] | null;
  /** `alarms:view_details`, or answered "coming" / "coming later" to the current round. */
  canViewDetails: boolean;
}

export interface InterventionSearchResponse {
  interventions: InterventionListItem[];
  total: number;
}

export interface InterventionStats {
  today: number;
  thisWeek: number;
  thisMonth: number;
}

export type InterventionStatsPeriod = 'today' | 'week' | 'month';

export const INTERVENTION_STATS_PERIOD_LABELS: Record<InterventionStatsPeriod, string> = {
  today: 'Heute',
  week: 'Diese Woche',
  month: 'Dieser Monat',
};

export interface InterventionStatsByUnitItem {
  unitId: string;
  unitName: string;
  entityName: string | null;
  count: number;
}

export interface InterventionStatsByUnitResponse {
  period: InterventionStatsPeriod;
  total: number;
  units: InterventionStatsByUnitItem[];
}

export async function fetchInterventionStats(): Promise<InterventionStats> {
  const res = await authFetch('/api/alarms/stats');
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    if (res.status === 403) throw new Error('Missing permission for interventions');
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error((err as { error?: string }).error ?? 'Failed to fetch intervention stats');
  }
  return res.json() as Promise<InterventionStats>;
}

export async function fetchInterventionStatsByUnit(
  period: InterventionStatsPeriod
): Promise<InterventionStatsByUnitResponse> {
  const res = await authFetch(`/api/alarms/stats/by-unit?period=${period}`);
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    if (res.status === 403) throw new Error('Missing permission for interventions');
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error((err as { error?: string }).error ?? 'Failed to fetch intervention stats');
  }
  return res.json() as Promise<InterventionStatsByUnitResponse>;
}

export interface LiveInterventionNotification {
  eventType: 'intervention_created';
  alarmId: string;
  incidentNumber: string;
  keyword: string | null;
  resourceCalled: string | null;
  rosterId: string | null;
  alarmDatetime: string | null;
}

export interface LiveInternshipRequestNotification {
  eventType: 'internship_request_created';
  requestId: string;
  traineeName: string;
  internshipName: string;
}

export interface LiveInternshipRequestCompletedNotification {
  eventType: 'internship_request_completed';
  requestId: string;
  preceptorName: string;
  internshipName: string;
}

export interface LiveInternshipRequestRejectedNotification {
  eventType: 'internship_request_rejected';
  requestId: string;
  preceptorName: string;
  internshipName: string;
  rejectionReason?: string | null;
}

export interface LiveMemberInternshipAssignedNotification {
  eventType: 'member_internship_assigned';
  memberInternshipId: string;
  internshipName: string;
  preceptorName: string;
  preceptorEmail?: string | null;
}

/** Broadcast to every subscriber when a backup member answers; counts only, no names. */
export interface LiveAlarmResponseUpdatedNotification {
  eventType: 'alarm_response_updated';
  alarmId: string;
  incidentNumber: string;
  counts: AlarmResponseCounts;
}

/** Targeted notifications that land in the bell menu. */
export type LiveNotification =
  | LiveInterventionNotification
  | LiveInternshipRequestNotification
  | LiveInternshipRequestCompletedNotification
  | LiveInternshipRequestRejectedNotification
  | LiveMemberInternshipAssignedNotification;

/** Everything the stream can emit: bell notifications plus cache-invalidation events. */
export type LiveStreamEvent = LiveNotification | LiveAlarmResponseUpdatedNotification;

function isLiveStreamEvent(value: unknown): value is LiveStreamEvent {
  if (!value || typeof value !== 'object') return false;
  const eventType = (value as { eventType?: unknown }).eventType;
  return (
    eventType === 'intervention_created' ||
    eventType === 'internship_request_created' ||
    eventType === 'internship_request_completed' ||
    eventType === 'internship_request_rejected' ||
    eventType === 'member_internship_assigned' ||
    eventType === 'alarm_response_updated'
  );
}

export async function fetchInterventions(query?: {
  q?: string;
  limit?: number;
  offset?: number;
}): Promise<InterventionSearchResponse> {
  const params = new URLSearchParams();
  if (query?.q?.trim()) params.set('q', query.q.trim());
  if (query?.limit !== undefined) params.set('limit', String(query.limit));
  if (query?.offset !== undefined) params.set('offset', String(query.offset));

  const suffix = params.size > 0 ? `?${params.toString()}` : '';
  const res = await authFetch(`/api/alarms${suffix}`);
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    if (res.status === 403) throw new Error('Keine Berechtigung für Einsätze');
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error((err as { error?: string }).error ?? 'Failed to fetch interventions');
  }

  const data = (await res.json()) as {
    alarms?: Array<Record<string, unknown>>;
    total?: number;
  };

  const interventions = (data.alarms ?? []).map((row) => ({
    id: row.id as string,
    incidentNumber: row.incidentNumber as string,
    alarmDatetime: (row.alarmDatetime as string) ?? null,
    keyword: (row.keyword as string) ?? null,
    description: (row.description as string) ?? null,
    createdAt: row.createdAt as string,
    targetObject: (row.targetObject as string) ?? null,
    targetStreet: (row.targetStreet as string) ?? null,
    targetLocality: (row.targetLocality as string) ?? null,
    targetMunicipality: (row.targetMunicipality as string) ?? null,
    resourceCalled: (row.resourceCalled as string) ?? null,
    resources: ((row.resources as Array<Record<string, unknown>> | null) ?? null)?.map(
      (resourceRow) => ({
        resource: String(resourceRow.resource ?? ''),
        status: String(resourceRow.status ?? ''),
      })
    ) ?? null,
    canViewDetails: row.canViewDetails === true,
  }));

  return {
    interventions,
    total: data.total ?? interventions.length,
  };
}

export interface InterventionDetail {
  id: string;
  incidentNumber: string;
  keyword: string | null;
  description: string | null;
  targetStreet: string | null;
  targetSegment: string | null;
  targetLocality: string | null;
  targetMunicipality: string | null;
  targetRegion: string | null;
  targetObject: string | null;
  targetObjectType: string | null;
  longitude: number | null;
  latitude: number | null;
  transportStreet: string | null;
  transportLocality: string | null;
  transportCity: string | null;
  resourceCalled: string | null;
  resources: InterventionResource[] | null;
  alarmDatetime: string | null;
  rosterId: string | null;
  createdAt: string;
  /** Retention period over: patient, street, coordinates etc. are removed or about to be. */
  detailsExpired: boolean;
  calledShift: RosterShift | null;
  /** Every called unit with a shift at the alarm time, the linked (`rosterId`) shift first. */
  calledShifts: CalledShift[];
}

export interface RecentInterventionItem {
  id: string;
  incidentNumber: string;
  keyword: string | null;
  resourceCalled: string | null;
  alarmDatetime: string | null;
  /** Same rule as `InterventionListItem.canViewDetails`. */
  canViewDetails: boolean;
}

function mapInterventionDetail(data: Record<string, unknown>): InterventionDetail {
  return {
    id: String(data.id),
    incidentNumber: String(data.incidentNumber),
    keyword: (data.keyword as string) ?? null,
    description: (data.description as string) ?? null,
    targetStreet: (data.targetStreet as string) ?? null,
    targetSegment: (data.targetSegment as string) ?? null,
    targetLocality: (data.targetLocality as string) ?? null,
    targetMunicipality: (data.targetMunicipality as string) ?? null,
    targetRegion: (data.targetRegion as string) ?? null,
    targetObject: (data.targetObject as string) ?? null,
    targetObjectType: (data.targetObjectType as string) ?? null,
    longitude: (data.longitude as number) ?? null,
    latitude: (data.latitude as number) ?? null,
    transportStreet: (data.transportStreet as string) ?? null,
    transportLocality: (data.transportLocality as string) ?? null,
    transportCity: (data.transportCity as string) ?? null,
    detailsExpired: data.detailsExpired === true,
    resourceCalled: (data.resourceCalled as string) ?? null,
    resources:
      ((data.resources as Array<Record<string, unknown>> | null) ?? null)?.map((resourceRow) => ({
        resource: String(resourceRow.resource ?? ''),
        status: String(resourceRow.status ?? ''),
      })) ?? null,
    alarmDatetime: (data.alarmDatetime as string) ?? null,
    rosterId: (data.rosterId as string) ?? null,
    createdAt: String(data.createdAt),
    ...parseCalledShifts(data),
  };
}

export async function fetchInterventionDetail(alarmId: string): Promise<InterventionDetail> {
  const res = await authFetch(`/api/alarms/${encodeURIComponent(alarmId)}`);
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    if (res.status === 403) throw new Error('Kein Zugriff auf diesen Einsatz');
    if (res.status === 404) throw new Error('Einsatz nicht gefunden');
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error((err as { error?: string }).error ?? 'Einsatz konnte nicht geladen werden');
  }
  const data = (await res.json()) as Record<string, unknown>;
  return mapInterventionDetail(data);
}

export async function fetchRecentInterventions(): Promise<RecentInterventionItem[]> {
  const res = await authFetch('/api/alarms/recent');
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    if (res.status === 403) throw new Error('Keine Berechtigung für Einsätze');
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error((err as { error?: string }).error ?? 'Failed to fetch recent interventions');
  }
  const data = (await res.json()) as { interventions?: Array<Record<string, unknown>> };
  return (data.interventions ?? []).map((row) => ({
    id: String(row.id),
    incidentNumber: String(row.incidentNumber),
    keyword: (row.keyword as string) ?? null,
    resourceCalled: (row.resourceCalled as string) ?? null,
    alarmDatetime: (row.alarmDatetime as string) ?? null,
    canViewDetails: row.canViewDetails === true,
  }));
}

export async function subscribeToLiveNotifications(
  handlers: {
    onMessage: (event: LiveStreamEvent) => void;
    onError?: (error: unknown) => void;
  },
  signal?: AbortSignal
): Promise<void> {
  const response = await authFetch('/api/alarms/stream', {
    method: 'GET',
    headers: {
      Accept: 'text/event-stream',
    },
    signal,
  });

  if (!response.ok || !response.body) {
    throw new Error('Failed to subscribe to live notifications');
  }

  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let buffer = '';
  let data = '';

  const emitIfComplete = () => {
    if (!data) return;
    try {
      const parsed: unknown = JSON.parse(data);
      if (!isLiveStreamEvent(parsed)) {
        handlers.onError?.(new Error('Unknown notification payload'));
        return;
      }
      handlers.onMessage(parsed);
    } catch (error) {
      handlers.onError?.(error);
    } finally {
      data = '';
    }
  };

  try {
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;

      buffer += decoder.decode(value, { stream: true });
      const lines = buffer.split('\n');
      buffer = lines.pop() ?? '';

      for (const rawLine of lines) {
        const line = rawLine.replace(/\r$/, '');
        if (line === '') {
          emitIfComplete();
          continue;
        }
        if (line.startsWith(':')) continue;
        if (line.startsWith('event:')) {
          continue;
        }
        if (line.startsWith('data:')) {
          const valuePart = line.slice('data:'.length).trim();
          data = data ? `${data}\n${valuePart}` : valuePart;
        }
      }
    }
  } finally {
    reader.releaseLock();
  }
}

/** @deprecated Use subscribeToLiveNotifications */
export const subscribeToInterventionNotifications = subscribeToLiveNotifications;

export async function fetchUnits(): Promise<UnitItem[]> {
  const res = await authFetch('/api/rosters');
  if (!res.ok) {
    if (res.status === 401) {
      throw new Error('Session expired');
    }
    const err = await res.json().catch(() => ({ message: res.statusText }));
    throw new Error(err.message ?? 'Failed to fetch units');
  }
  const data = (await res.json()) as Array<Record<string, unknown>>;
  return data.map((u) => ({
    id: u.id as string,
    name: u.name as string,
    entityName: (u.entity_name as string) ?? null,
    vehicleName: (u.vehicle_name as string) ?? null,
    rosterType: (u.roster_type as string) ?? null,
    currentShiftStatus: (u.current_shift_status as string) ?? null,
  }));
}

export interface RosterAssignment {
  positionName: string;
  positionOrder: number;
  /** Present when the position is filled by a linked user */
  userId: string | null;
  userHandle: string | null;
  userDisplayName: string;
  asProfessional: boolean | null;
  isBarracked: boolean | null;
}

function mapRosterAssignment(a: Record<string, unknown>): RosterAssignment {
  const uid = a.user_id;
  return {
    positionName: a.position_name as string,
    positionOrder: Number(a.position_order ?? 0),
    userId: uid != null ? String(uid) : null,
    userHandle: (a.user_handle as string) ?? null,
    userDisplayName: (a.user_display_name as string) ?? '',
    asProfessional: (a.as_professional as boolean) ?? null,
    isBarracked: (a.is_barracked as boolean) ?? null,
  };
}

export interface RosterShift {
  id: string;
  startAt: string;
  endAt: string;
  status: string;
  assignments: RosterAssignment[];
}

/** A roster an alarm called, labelled with its unit. */
export interface CalledShift {
  unitId: string;
  unitName: string;
  shift: RosterShift;
}

export interface UnitRosterUnit extends UnitItem {
  rosterType: string | null;
}

export interface LastInterventionSummary {
  id: string;
  incidentNumber: string;
  keyword: string | null;
  description: string | null;
  targetStreet: string | null;
  targetLocality: string | null;
  targetMunicipality: string | null;
  targetRegion: string | null;
  targetObject: string | null;
  latitude: number | null;
  longitude: number | null;
  alarmDatetime: string | null;
  rosterId: string | null;
}

export interface UnitRoster {
  unit: UnitRosterUnit;
  shifts: RosterShift[];
  lastIntervention?: LastInterventionSummary | null;
}

export interface KioskUnitLayout {
  unitId: string;
  sortOrder: number;
  /** 1–12 on a 12-column grid */
  colSpan: number;
  /** null = use display-wide default */
  shiftsBeforeCurrent: number | null;
  /** null = use display-wide default */
  shiftsAfterCurrent: number | null;
}

export type KioskTheme = 'light' | 'dark' | 'system';

export type KioskCalendarWindowMode = 'days' | 'events';

export interface KioskDisplaySettings {
  shiftsBeforeCurrent: number;
  shiftsAfterCurrent: number;
  showPositionNames: boolean;
  showClock: boolean;
  showAlarms: boolean;
  alarmVisibleMinutes: number;
  /** Rückmeldungen on the active alarm (only with `showAlarms`). */
  showResponses: boolean;
  title: string | null;
  refreshIntervalSeconds: number;
  theme: KioskTheme;
  unitLayouts: KioskUnitLayout[];
  calendarColumnWidthPercent: number;
  calendarWindowMode: KioskCalendarWindowMode;
  calendarWindowDays: number;
  calendarWindowEvents: number;
}

export interface KioskIcalEvent {
  id: string;
  summary: string;
  location?: string | null;
  description?: string | null;
  startAt: string;
  endAt: string;
  allDay: boolean;
}

export interface KioskPublicCalendarFeed {
  feedId: string;
  name: string;
  color: string;
  icon: string;
  events: KioskIcalEvent[];
  fetchedAt: string | null;
}

export interface KioskCalendarsPayload {
  calendars: KioskPublicCalendarFeed[];
  settings: {
    calendarColumnWidthPercent: number;
    calendarWindowMode: KioskCalendarWindowMode;
    calendarWindowDays: number;
    calendarWindowEvents: number;
    minRefreshIntervalSeconds: number;
  };
}

export interface KioskRostersPayload {
  display: {
    id: string;
    name: string;
    settings: KioskDisplaySettings;
  };
  rosters: UnitRoster[];
}

function mapKioskUnitLayout(raw: Record<string, unknown>): KioskUnitLayout {
  const uid = raw.unitId ?? raw.unit_id;
  return {
    unitId: uid != null ? String(uid) : '',
    sortOrder: Number(raw.sortOrder ?? raw.sort_order ?? 0),
    colSpan: Math.min(12, Math.max(1, Number(raw.colSpan ?? raw.col_span ?? 6))),
    shiftsBeforeCurrent:
      raw.shiftsBeforeCurrent != null || raw.shifts_before_current != null
        ? Number(raw.shiftsBeforeCurrent ?? raw.shifts_before_current)
        : null,
    shiftsAfterCurrent:
      raw.shiftsAfterCurrent != null || raw.shifts_after_current != null
        ? Number(raw.shiftsAfterCurrent ?? raw.shifts_after_current)
        : null,
  };
}

function mapKioskTheme(raw: unknown): KioskTheme {
  const t = String(raw ?? 'dark').toLowerCase();
  if (t === 'light' || t === 'system') return t;
  return 'dark';
}

function mapKioskSettings(raw: Record<string, unknown>): KioskDisplaySettings {
  const layoutsRaw = raw.unitLayouts ?? raw.unit_layouts;
  const unitLayouts = Array.isArray(layoutsRaw)
    ? (layoutsRaw as Array<Record<string, unknown>>).map(mapKioskUnitLayout).filter((l) => l.unitId)
    : [];
  return {
    shiftsBeforeCurrent: Number(raw.shiftsBeforeCurrent ?? raw.shifts_before_current ?? 0),
    shiftsAfterCurrent: Number(raw.shiftsAfterCurrent ?? raw.shifts_after_current ?? 2),
    showPositionNames: Boolean(raw.showPositionNames ?? raw.show_position_names ?? true),
    showClock: Boolean(raw.showClock ?? raw.show_clock ?? true),
    showAlarms: Boolean(raw.showAlarms ?? raw.show_alarms ?? true),
    alarmVisibleMinutes: Number(raw.alarmVisibleMinutes ?? raw.alarm_visible_minutes ?? 15),
    showResponses: Boolean(raw.showResponses ?? raw.show_responses ?? true),
    title: (raw.title as string | null | undefined) ?? null,
    refreshIntervalSeconds: Number(raw.refreshIntervalSeconds ?? raw.refresh_interval_seconds ?? 45),
    theme: mapKioskTheme(raw.theme),
    unitLayouts,
    calendarColumnWidthPercent: Number(
      raw.calendarColumnWidthPercent ?? raw.calendar_column_width_percent ?? 35
    ),
    calendarWindowMode:
      String(raw.calendarWindowMode ?? raw.calendar_window_mode ?? 'days').toLowerCase() === 'events'
        ? 'events'
        : 'days',
    calendarWindowDays: Number(raw.calendarWindowDays ?? raw.calendar_window_days ?? 14),
    calendarWindowEvents: Number(raw.calendarWindowEvents ?? raw.calendar_window_events ?? 20),
  };
}

function mapKioskIcalEvent(raw: Record<string, unknown>): KioskIcalEvent {
  return {
    id: String(raw.id),
    summary: String(raw.summary ?? ''),
    location: (raw.location as string | null | undefined) ?? null,
    description: (raw.description as string | null | undefined) ?? null,
    startAt: String(raw.startAt ?? raw.start_at),
    endAt: String(raw.endAt ?? raw.end_at),
    allDay: Boolean(raw.allDay ?? raw.all_day),
  };
}

export interface OverviewCalendarsPayload {
  calendars: KioskPublicCalendarFeed[];
  settings: {
    calendarWindowMode: KioskCalendarWindowMode;
    calendarWindowDays: number;
    calendarWindowEvents: number;
  };
}

export async function fetchOverviewCalendars(): Promise<OverviewCalendarsPayload> {
  const res = await authFetch('/api/auth/me/calendars');
  if (!res.ok) {
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error((err as { error?: string }).error ?? 'Kalender konnten nicht geladen werden');
  }
  const data = (await res.json()) as Record<string, unknown>;
  const settingsRaw = (data.settings as Record<string, unknown>) ?? {};
  const calendarsRaw = (data.calendars as Array<Record<string, unknown>>) ?? [];
  return {
    calendars: calendarsRaw.map((c) => ({
      feedId: String(c.feedId ?? c.feed_id),
      name: String(c.name ?? ''),
      color: String(c.color ?? '#3b82f6'),
      icon: String(c.icon ?? 'calendar'),
      fetchedAt: (c.fetchedAt ?? c.fetched_at) as string | null,
      events: ((c.events as Array<Record<string, unknown>>) ?? []).map(mapKioskIcalEvent),
    })),
    settings: {
      calendarWindowMode:
        String(settingsRaw.calendarWindowMode ?? settingsRaw.calendar_window_mode ?? 'days').toLowerCase() ===
          'events'
          ? 'events'
          : 'days',
      calendarWindowDays: Number(settingsRaw.calendarWindowDays ?? settingsRaw.calendar_window_days ?? 7),
      calendarWindowEvents: Number(
        settingsRaw.calendarWindowEvents ?? settingsRaw.calendar_window_events ?? 20
      ),
    },
  };
}

export async function fetchKioskCalendars(token: string): Promise<KioskCalendarsPayload> {
  const res = await fetch(apiUrl('/api/public/kiosk/calendars'), {
    headers: {
      Authorization: `Bearer ${token.trim()}`,
      Accept: 'application/json',
    },
  });
  if (!res.ok) {
    if (res.status === 401) throw new Error('Ungültiger oder widerrufener Kiosk-Link');
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error((err as { error?: string }).error ?? 'Kalender konnten nicht geladen werden');
  }
  const data = (await res.json()) as Record<string, unknown>;
  const settingsRaw = (data.settings as Record<string, unknown>) ?? {};
  const calendarsRaw = (data.calendars as Array<Record<string, unknown>>) ?? [];
  return {
    calendars: calendarsRaw.map((c) => ({
      feedId: String(c.feedId ?? c.feed_id),
      name: String(c.name ?? ''),
      color: String(c.color ?? '#3b82f6'),
      icon: String(c.icon ?? 'calendar'),
      fetchedAt: (c.fetchedAt ?? c.fetched_at) as string | null,
      events: ((c.events as Array<Record<string, unknown>>) ?? []).map(mapKioskIcalEvent),
    })),
    settings: {
      calendarColumnWidthPercent: Number(
        settingsRaw.calendarColumnWidthPercent ?? settingsRaw.calendar_column_width_percent ?? 35
      ),
      calendarWindowMode:
        String(settingsRaw.calendarWindowMode ?? settingsRaw.calendar_window_mode ?? 'days').toLowerCase() ===
          'events'
          ? 'events'
          : 'days',
      calendarWindowDays: Number(settingsRaw.calendarWindowDays ?? settingsRaw.calendar_window_days ?? 14),
      calendarWindowEvents: Number(
        settingsRaw.calendarWindowEvents ?? settingsRaw.calendar_window_events ?? 20
      ),
      minRefreshIntervalSeconds: Number(
        settingsRaw.minRefreshIntervalSeconds ?? settingsRaw.min_refresh_interval_seconds ?? 60
      ),
    },
  };
}

export function kioskColSpanForUnit(settings: KioskDisplaySettings, unitId: string): number {
  const l = settings.unitLayouts.find((x) => x.unitId === unitId);
  return Math.min(12, Math.max(1, l?.colSpan ?? 6));
}

export const KIOSK_ALARM_POLL_MS = 5_000;

export interface KioskActiveAlarm {
  unitName: string;
  unitId: string;
  intervention: LastInterventionSummary;
  calledShift: RosterShift | null;
  /** Every called roster, primary first; `[]` when nothing matches. */
  calledShifts: CalledShift[];
  /** Absent when the display hides them, no round was started, or the lookup failed. */
  responses?: KioskAlarmResponses;
}

/** A responder as the kiosk shows them (no user id, no handle). */
export interface KioskResponder {
  displayName: string;
  role: RespondentRole;
  respondedAt: string | null;
}

export interface KioskAlarmResponses {
  isOpen: boolean;
  respondUntil: string;
  backupRequestedAt: string | null;
  backupGroupName: string | null;
  counts: AlarmResponseCounts;
  coming: KioskResponder[];
  comingLater: KioskResponder[];
}

function parseCalledShift(raw: Record<string, unknown>): CalledShift | null {
  const shift = parseRosterShift(raw.shift as Record<string, unknown> | null | undefined);
  if (!shift) return null;
  return {
    unitId: String(raw.unitId ?? raw.unit_id ?? ''),
    unitName: String(raw.unitName ?? raw.unit_name ?? ''),
    shift,
  };
}

/**
 * `calledShift` plus `calledShifts`. A backend from before `calledShifts` sends only
 * `calledShift`; it becomes the single entry, without a unit label.
 */
function parseCalledShifts(raw: Record<string, unknown>): {
  calledShift: RosterShift | null;
  calledShifts: CalledShift[];
} {
  const calledShift = parseRosterShift(
    (raw.calledShift ?? raw.called_shift) as Record<string, unknown> | null | undefined
  );
  const list = raw.calledShifts ?? raw.called_shifts;
  if (Array.isArray(list)) {
    const calledShifts = (list as Array<Record<string, unknown>>)
      .map(parseCalledShift)
      .filter((entry): entry is CalledShift => entry !== null);
    return { calledShift: calledShift ?? calledShifts[0]?.shift ?? null, calledShifts };
  }
  return {
    calledShift,
    calledShifts: calledShift ? [{ unitId: '', unitName: '', shift: calledShift }] : [],
  };
}

function parseKioskResponder(raw: Record<string, unknown>): KioskResponder {
  return {
    displayName: String(raw.displayName ?? raw.display_name ?? ''),
    role: (raw.role === 'backup' ? 'backup' : 'on_duty') satisfies RespondentRole,
    respondedAt: ((raw.respondedAt ?? raw.responded_at) as string | null | undefined) ?? null,
  };
}

function parseKioskResponders(raw: unknown): KioskResponder[] {
  return Array.isArray(raw) ? (raw as Array<Record<string, unknown>>).map(parseKioskResponder) : [];
}

function parseKioskAlarmResponses(
  raw: Record<string, unknown> | null | undefined
): KioskAlarmResponses | undefined {
  if (!raw) return undefined;
  const counts = (raw.counts ?? {}) as Record<string, unknown>;
  return {
    isOpen: Boolean(raw.isOpen ?? raw.is_open),
    respondUntil: String(raw.respondUntil ?? raw.respond_until ?? ''),
    backupRequestedAt:
      ((raw.backupRequestedAt ?? raw.backup_requested_at) as string | null | undefined) ?? null,
    backupGroupName:
      ((raw.backupGroupName ?? raw.backup_group_name) as string | null | undefined) ?? null,
    counts: {
      coming: Number(counts.coming ?? 0),
      comingLater: Number(counts.comingLater ?? counts.coming_later ?? 0),
      notComing: Number(counts.notComing ?? counts.not_coming ?? 0),
      noAnswer: Number(counts.noAnswer ?? counts.no_answer ?? 0),
      eligible: Number(counts.eligible ?? 0),
    },
    coming: parseKioskResponders(raw.coming),
    comingLater: parseKioskResponders(raw.comingLater ?? raw.coming_later),
  };
}

function parseRosterShift(raw: Record<string, unknown> | null | undefined): RosterShift | null {
  if (!raw) return null;
  return {
    id: String(raw.id),
    startAt: String(raw.startAt ?? raw.start_at),
    endAt: String(raw.endAt ?? raw.end_at),
    status: String(raw.status),
    assignments: ((raw.assignments as Array<Record<string, unknown>>) ?? []).map(mapRosterAssignment),
  };
}

export async function fetchKioskActiveAlarm(token: string): Promise<{ activeAlarm: KioskActiveAlarm | null }> {
  const res = await fetch(apiUrl('/api/public/kiosk/alarm'), {
    headers: {
      Authorization: `Bearer ${token.trim()}`,
      Accept: 'application/json',
    },
  });
  if (!res.ok) {
    if (res.status === 401) throw new Error('Ungültiger oder widerrufener Kiosk-Link');
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error((err as { error?: string }).error ?? 'Alarm-Status konnte nicht geladen werden');
  }
  const data = (await res.json()) as Record<string, unknown>;
  const raw = (data.activeAlarm ?? data.active_alarm) as Record<string, unknown> | null | undefined;
  if (!raw) return { activeAlarm: null };
  const interventionRaw = raw.intervention as Record<string, unknown> | null | undefined;
  const intervention = parseLastIntervention(interventionRaw);
  if (!intervention) return { activeAlarm: null };
  return {
    activeAlarm: {
      unitName: String(raw.unitName ?? raw.unit_name ?? ''),
      unitId: String(raw.unitId ?? raw.unit_id ?? ''),
      intervention,
      ...parseCalledShifts(raw),
      responses: parseKioskAlarmResponses(
        (raw.responses ?? null) as Record<string, unknown> | null
      ),
    },
  };
}

export async function fetchKioskRosters(token: string): Promise<KioskRostersPayload> {
  const res = await fetch(apiUrl('/api/public/kiosk/rosters'), {
    headers: {
      Authorization: `Bearer ${token.trim()}`,
      Accept: 'application/json',
    },
  });
  if (!res.ok) {
    if (res.status === 401) throw new Error('Ungültiger oder widerrufener Kiosk-Link');
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error((err as { error?: string }).error ?? 'Kiosk-Daten konnten nicht geladen werden');
  }
  const data = (await res.json()) as Record<string, unknown>;
  const display = data.display as Record<string, unknown>;
  const settingsRaw = (display.settings as Record<string, unknown>) ?? {};
  const rostersRaw = (data.rosters as Array<Record<string, unknown>>) ?? [];
  return {
    display: {
      id: String(display.id),
      name: String(display.name ?? ''),
      settings: mapKioskSettings(settingsRaw),
    },
    rosters: rostersRaw.map(parseUnitRoster),
  };
}

export interface MyCurrentShift {
  unit: {
    id: string;
    name: string;
    entityName: string | null;
    vehicleName: string | null;
    rosterType: string | null;
  };
  shift: RosterShift;
}

export async function fetchMyCurrentShift(): Promise<MyCurrentShift | null> {
  const res = await authFetch('/api/rosters/me/current');
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    const err = await res.json().catch(() => ({ message: res.statusText }));
    throw new Error((err as { message?: string }).message ?? 'Failed to fetch current shift');
  }
  const data = (await res.json()) as Record<string, unknown> | null;
  if (!data) return null;
  const unit = data.unit as Record<string, unknown>;
  const shift = data.shift as Record<string, unknown>;
  return {
    unit: {
      id: unit.id as string,
      name: unit.name as string,
      entityName: (unit.entity_name as string) ?? null,
      vehicleName: (unit.vehicle_name as string) ?? null,
      rosterType: (unit.roster_type as string) ?? null,
    },
    shift: {
      id: shift.id as string,
      startAt: shift.start_at as string,
      endAt: shift.end_at as string,
      status: shift.status as string,
      assignments: ((shift.assignments as Array<Record<string, unknown>>) ?? []).map(mapRosterAssignment),
    },
  };
}

/**
 * Same shape as my current shift, as a list.
 * Use `scope`: `current` = laufende und kommende Schichten; `completed_7d` = beendete der letzten 7 Tage.
 */
export type ShiftListItem = {
  unit: MyCurrentShift['unit'];
  shift: RosterShift;
};

export type MyShiftsScope = 'current' | 'completed_7d';

export async function fetchMyShifts(scope: MyShiftsScope = 'current'): Promise<ShiftListItem[]> {
  const params = new URLSearchParams({ scope });
  const res = await authFetch(`/api/rosters/me/shifts?${params}`);
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    const err = await res.json().catch(() => ({ message: res.statusText }));
    throw new Error((err as { message?: string }).message ?? 'Failed to fetch shifts');
  }
  const data = (await res.json()) as Array<Record<string, unknown>>;
  return data.map(parseShiftListItem);
}

function parseShiftListItem(data: Record<string, unknown>): ShiftListItem {
  const unit = data.unit as Record<string, unknown>;
  const shift = data.shift as Record<string, unknown>;
  return {
    unit: {
      id: unit.id as string,
      name: unit.name as string,
      entityName: (unit.entity_name as string) ?? null,
      vehicleName: (unit.vehicle_name as string) ?? null,
      rosterType: (unit.roster_type as string) ?? null,
    },
    shift: {
      id: shift.id as string,
      startAt: shift.start_at as string,
      endAt: shift.end_at as string,
      status: shift.status as string,
      assignments: ((shift.assignments as Array<Record<string, unknown>>) ?? []).map(mapRosterAssignment),
    },
  };
}

export interface RosterMemberSearchHit {
  id: string;
  handle: string;
  displayName: string;
  /** false for deactivated accounts */
  isActive: boolean;
}

export async function searchRosterMembers(q: string): Promise<RosterMemberSearchHit[]> {
  const params = new URLSearchParams({ q: q.trim() });
  const res = await authFetch(`/api/rosters/members/search?${params}`);
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    const err = await res.json().catch(() => ({ message: res.statusText }));
    throw new Error((err as { message?: string }).message ?? 'Search failed');
  }
  const raw = (await res.json()) as Array<Record<string, unknown>>;
  return raw.map((row) => ({
    id: row.id as string,
    handle: row.handle as string,
    displayName: (row.displayName as string) ?? (row.display_name as string),
    isActive: (row.isActive as boolean) ?? (row.is_active as boolean) ?? true,
  }));
}

export async function fetchMemberShifts(
  userId: string,
  scope: MyShiftsScope = 'current'
): Promise<ShiftListItem[]> {
  const params = new URLSearchParams({ scope });
  const res = await authFetch(`/api/rosters/members/${userId}/shifts?${params}`);
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    if (res.status === 404) throw new Error('User not found');
    const err = await res.json().catch(() => ({ message: res.statusText }));
    throw new Error((err as { message?: string }).message ?? 'Failed to fetch shifts');
  }
  const data = (await res.json()) as Array<Record<string, unknown>>;
  return data.map(parseShiftListItem);
}

function parseLastIntervention(raw: Record<string, unknown> | null | undefined): LastInterventionSummary | null {
  if (!raw) return null;
  return {
    id: String(raw.id),
    incidentNumber: String(raw.incidentNumber ?? raw.incident_number ?? ''),
    keyword: (raw.keyword as string | null | undefined) ?? null,
    description: (raw.description as string | null | undefined) ?? null,
    targetStreet: (raw.targetStreet as string | null | undefined) ?? (raw.target_street as string | null | undefined) ?? null,
    targetLocality: (raw.targetLocality as string | null | undefined) ?? (raw.target_locality as string | null | undefined) ?? null,
    targetMunicipality:
      (raw.targetMunicipality as string | null | undefined) ?? (raw.target_municipality as string | null | undefined) ?? null,
    targetRegion:
      (raw.targetRegion as string | null | undefined) ?? (raw.target_region as string | null | undefined) ?? null,
    targetObject: (raw.targetObject as string | null | undefined) ?? (raw.target_object as string | null | undefined) ?? null,
    latitude: (() => {
      const v = raw.latitude ?? raw.lat;
      if (v == null) return null;
      const n = Number(v);
      return Number.isFinite(n) ? n : null;
    })(),
    longitude: (() => {
      const v = raw.longitude ?? raw.lon ?? raw.lng;
      if (v == null) return null;
      const n = Number(v);
      return Number.isFinite(n) ? n : null;
    })(),
    alarmDatetime: (raw.alarmDatetime as string | null | undefined) ?? (raw.alarm_datetime as string | null | undefined) ?? null,
    rosterId: (raw.rosterId as string | null | undefined) ?? (raw.roster_id as string | null | undefined) ?? null,
  };
}

export function parseUnitRoster(data: Record<string, unknown>): UnitRoster {
  const unit = data.unit as Record<string, unknown>;
  const shifts = (data.shifts as Array<Record<string, unknown>>) ?? [];
  return {
    unit: {
      id: unit.id as string,
      name: unit.name as string,
      entityName: (unit.entity_name as string) ?? null,
      vehicleName: (unit.vehicle_name as string) ?? null,
      rosterType: (unit.roster_type as string) ?? null,
      currentShiftStatus: null,
    } as UnitRosterUnit,
    shifts: shifts.map((s) => ({
      id: s.id as string,
      startAt: s.start_at as string,
      endAt: s.end_at as string,
      status: s.status as string,
      assignments: ((s.assignments as Array<Record<string, unknown>>) ?? []).map(mapRosterAssignment),
    })),
    lastIntervention: parseLastIntervention(
      (data.lastIntervention ?? data.last_intervention) as Record<string, unknown> | null | undefined
    ),
  };
}

export async function fetchUnitRoster(unitId: string): Promise<UnitRoster> {
  const res = await authFetch(`/api/rosters/${unitId}`);
  if (!res.ok) {
    if (res.status === 404) throw new Error('Unit not found');
    if (res.status === 401) throw new Error('Session expired');
    const err = await res.json().catch(() => ({ message: res.statusText }));
    throw new Error((err as { message?: string }).message ?? 'Failed to fetch roster');
  }
  const data = (await res.json()) as Record<string, unknown>;
  return parseUnitRoster(data);
}

export interface TemplateEvaluationPoint {
  evaluationPointId: string;
  isRequired: boolean;
  pointName: string;
  pointDescription: string | null;
  categoryId: string;
  categoryName: string;
}

function formatInternshipRequestError(raw: string): string {
  if (/^Shift .+ is already part of another pending or completed request$/.test(raw)) {
    return 'Mindestens eine ausgewählte Schicht gehört bereits zu einer offenen oder abgeschlossenen Anfrage.';
  }
  if (raw === 'At least one evaluation point is required') {
    return 'Bitte wählen Sie mindestens einen Bewertungspunkt.';
  }
  if (raw === 'At least one shift is required') {
    return 'Bitte wählen Sie mindestens eine Schicht.';
  }
  if (raw === 'Exactly one intervention is required') {
    return 'Bitte wählen Sie genau einen Einsatz.';
  }
  if (raw === 'Preceptor must be assigned to at least one of the selected shifts') {
    return 'Der Praxisbegleiter muss mindestens einer ausgewählten Schicht zugewiesen sein.';
  }
  if (raw === 'Preceptor must have internship_preceptor permission') {
    return 'Der gewählte Praxisbegleiter hat nicht die erforderliche Berechtigung.';
  }
  if (raw === 'Preceptor cannot be the same as trainee') {
    return 'Praxisbegleiter und Praktikant dürfen nicht dieselbe Person sein.';
  }
  if (raw === 'Evaluation point is not part of this internship template') {
    return 'Ein ausgewählter Bewertungspunkt gehört nicht zu diesem Praktikum.';
  }
  if (/^Shift .+ is not assigned to you, not completed, or outside the last 7 days$/.test(raw)) {
    return 'Eine ausgewählte Schicht ist ungültig, nicht abgeschlossen oder älter als 7 Tage.';
  }
  return raw;
}

async function throwInternshipApiError(res: Response, fallback: string): Promise<never> {
  const body = await res.json().catch(() => ({}));
  const raw =
    (body as { error?: string; message?: string }).error ??
    (body as { error?: string; message?: string }).message ??
    fallback;
  throw new Error(formatInternshipRequestError(raw));
}

export interface InternshipRequestListItem {
  id: string;
  status: string;
  captureMode?: string;
  createdAt: string;
  completedAt: string | null;
  memberInternshipId: string;
  internshipId: string;
  internshipName: string;
  traineeUserId: string;
  traineeHandle: string;
  traineeDisplayName: string;
  preceptorUserId: string;
  preceptorHandle: string;
  preceptorDisplayName: string;
  shiftTotalMinutes: number;
  pointCount: number;
}

export interface InternshipInterventionItem {
  id: string;
  incidentNumber: string;
  keyword: string | null;
  description: string | null;
  targetLocality: string | null;
  targetMunicipality: string | null;
  resourceCalled: string | null;
  alarmDatetime: string | null;
  rosterShiftId: string;
  unitName: string;
  shiftMembers: RosterAssignment[];
}

function parseInternshipInterventionItem(
  raw: Record<string, unknown>
): InternshipInterventionItem {
  return {
    id: String(raw.id),
    incidentNumber: String(raw.incidentNumber ?? raw.incident_number ?? ''),
    keyword: (raw.keyword as string) ?? null,
    description: (raw.description as string) ?? null,
    targetLocality: (raw.targetLocality as string) ?? (raw.target_locality as string) ?? null,
    targetMunicipality:
      (raw.targetMunicipality as string) ?? (raw.target_municipality as string) ?? null,
    resourceCalled: (raw.resourceCalled as string) ?? (raw.resource_called as string) ?? null,
    alarmDatetime: (raw.alarmDatetime as string) ?? (raw.alarm_datetime as string) ?? null,
    rosterShiftId: String(raw.rosterShiftId ?? raw.roster_shift_id ?? ''),
    unitName: String(raw.unitName ?? raw.unit_name ?? ''),
    shiftMembers: (
      (raw.shiftMembers ?? raw.shift_members) as Array<Record<string, unknown>> | undefined
    )?.map(mapRosterAssignment) ?? [],
  };
}

export interface InternshipRequestDetail {
  id: string;
  status: string;
  captureMode?: string;
  rejectionReason: string | null;
  createdAt: string;
  completedAt: string | null;
  memberInternshipId: string;
  traineeUserId: string;
  traineeHandle: string;
  traineeDisplayName: string;
  preceptorUserId: string;
  preceptorHandle: string;
  preceptorDisplayName: string;
  internshipId: string;
  internshipName: string;
  shifts: ShiftListItem[];
  points: Array<{ evaluationPointId: string; pointName: string; categoryName: string }>;
  evaluations: Array<{ evaluationPointId: string; stars: number; comment: string | null }>;
  interventions: InternshipInterventionItem[];
}

export interface InternshipPreceptorCandidate {
  userId: string;
  userHandle: string;
  displayName: string;
}

export async function fetchInternshipPreceptorCandidates(
  shiftIds: string[]
): Promise<InternshipPreceptorCandidate[]> {
  if (shiftIds.length === 0) return [];
  const params = new URLSearchParams({ shiftIds: shiftIds.join(',') });
  const res = await authFetch(`/api/internship-requests/preceptor-candidates?${params}`);
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load preceptor candidates');
  }
  return (await res.json()) as InternshipPreceptorCandidate[];
}

export interface ActiveMemberInternshipListItem {
  id: string;
  internshipId: string;
  internshipName: string;
  startedAt: string;
  trackStandbyHours: boolean;
  trackIncidents: boolean;
}

export interface MemberInternshipListItem {
  id: string;
  internshipId: string;
  internshipName: string;
  startedAt: string;
  completedAt: string | null;
  status: 'active' | 'completed' | 'cancelled' | string;
}

export interface MemberInternshipEvaluationStatItem {
  evaluationPointId: string;
  pointName: string;
  pointDescription: string | null;
  categoryId: string;
  categoryName: string;
  isRequired: boolean;
  requiredEvaluationCount: number | null;
  feedbackCount: number;
  averageStars: number | null;
}

export interface MemberInternshipEvaluationStats {
  id: string;
  internshipId: string;
  internshipName: string;
  startedAt: string;
  completedAt: string | null;
  status: string;
  requiredStandbyHours: number | null;
  completedStandbyHours: number;
  requiredIncidents: number | null;
  completedIncidents: number;
  points: MemberInternshipEvaluationStatItem[];
}

export async function fetchMyActiveMemberInternships(): Promise<ActiveMemberInternshipListItem[]> {
  const res = await authFetch('/api/internship-requests/active/member-internships');
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load active internships');
  }
  return (await res.json()) as ActiveMemberInternshipListItem[];
}

export async function fetchMyMemberInternships(): Promise<MemberInternshipListItem[]> {
  const res = await authFetch('/api/internship-requests/member-internships');
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load internships');
  }
  return (await res.json()) as MemberInternshipListItem[];
}

export async function fetchMemberInternshipEvaluationStats(
  memberInternshipId: string
): Promise<MemberInternshipEvaluationStats> {
  const res = await authFetch(
    `/api/internship-requests/member-internships/${memberInternshipId}/evaluation-stats`
  );
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load evaluation stats');
  }
  return (await res.json()) as MemberInternshipEvaluationStats;
}

export interface MemberInternshipEvaluationFeedbackItem {
  requestId: string;
  stars: number;
  comment: string | null;
  completedAt: string | null;
  preceptorHandle: string;
  preceptorDisplayName: string;
}

export async function fetchMemberInternshipEvaluationFeedbacks(
  memberInternshipId: string,
  evaluationPointId: string
): Promise<MemberInternshipEvaluationFeedbackItem[]> {
  const res = await authFetch(
    `/api/internship-requests/member-internships/${memberInternshipId}/evaluation-points/${evaluationPointId}/feedbacks`
  );
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load evaluation feedbacks');
  }
  return (await res.json()) as MemberInternshipEvaluationFeedbackItem[];
}

export async function fetchActiveTemplatePoints(
  memberInternshipId: string
): Promise<TemplateEvaluationPoint[]> {
  const params = new URLSearchParams({ memberInternshipId });
  const res = await authFetch(`/api/internship-requests/active/evaluation-points?${params}`);
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load evaluation points');
  }
  return (await res.json()) as TemplateEvaluationPoint[];
}

export async function fetchReservedShiftIds(
  memberInternshipId?: string
): Promise<string[]> {
  const params = new URLSearchParams();
  if (memberInternshipId) {
    params.set('memberInternshipId', memberInternshipId);
  }
  const query = params.toString();
  const res = await authFetch(
    `/api/internship-requests/active/reserved-shifts${query ? `?${query}` : ''}`
  );
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load reserved shifts');
  }
  const data = (await res.json()) as { shiftIds?: string[] };
  return data.shiftIds ?? [];
}

export type TraineeInterventionItem = InternshipInterventionItem;

export async function fetchTraineeInterventions(): Promise<TraineeInterventionItem[]> {
  const res = await authFetch('/api/internship-requests/active/interventions');
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load interventions');
  }
  const data = (await res.json()) as Array<Record<string, unknown>>;
  return data.map(parseInternshipInterventionItem);
}

export async function fetchReservedInterventionIds(
  memberInternshipId?: string
): Promise<string[]> {
  const params = new URLSearchParams();
  if (memberInternshipId) {
    params.set('memberInternshipId', memberInternshipId);
  }
  const query = params.toString();
  const res = await authFetch(
    `/api/internship-requests/active/reserved-interventions${query ? `?${query}` : ''}`
  );
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load reserved interventions');
  }
  const data = (await res.json()) as { alarmIds?: string[] };
  return data.alarmIds ?? [];
}

export async function fetchInternshipRequests(
  asRole: 'trainee' | 'preceptor' | 'training' | 'all'
): Promise<InternshipRequestListItem[]> {
  const params = new URLSearchParams({ as: asRole });
  const res = await authFetch(`/api/internship-requests?${params}`);
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load requests');
  }
  return (await res.json()) as InternshipRequestListItem[];
}

export interface InternshipRequestListPage {
  items: InternshipRequestListItem[];
  hasMore: boolean;
}

export async function fetchInternshipRequestsPage(
  asRole: 'training',
  options: { createdAfter: string } | { before: string; limit?: number }
): Promise<InternshipRequestListPage> {
  const params = new URLSearchParams({ as: asRole });
  if ('createdAfter' in options) {
    params.set('createdAfter', options.createdAfter);
  } else {
    params.set('before', options.before);
    params.set('limit', String(options.limit ?? 25));
  }
  const res = await authFetch(`/api/internship-requests?${params}`);
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load requests');
  }
  const data = (await res.json()) as InternshipRequestListPage;
  return { items: data.items ?? [], hasMore: data.hasMore ?? false };
}

export async function fetchInternshipRequestDetail(id: string): Promise<InternshipRequestDetail> {
  const res = await authFetch(`/api/internship-requests/${id}`);
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load request');
  }
  const data = (await res.json()) as Record<string, unknown>;
  const shifts = ((data.shifts as Array<Record<string, unknown>>) ?? []).map(parseShiftListItem);
  const interventions = (
    (data.interventions as Array<Record<string, unknown>>) ?? []
  ).map(parseInternshipInterventionItem);
  return { ...(data as unknown as InternshipRequestDetail), shifts, interventions };
}

export async function createInternshipRequest(body: {
  memberInternshipId: string;
  captureMode: 'shifts' | 'interventions';
  shiftIds?: string[];
  alarmIds?: string[];
  preceptorUserId: string;
  evaluationPointIds: string[];
}): Promise<{ id: string }> {
  const res = await authFetch('/api/internship-requests', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({
      memberInternshipId: body.memberInternshipId,
      captureMode: body.captureMode,
      shiftIds: body.shiftIds ?? [],
      alarmIds: body.alarmIds ?? [],
      preceptorUserId: body.preceptorUserId,
      evaluationPointIds: body.evaluationPointIds,
    }),
  });
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Request failed');
  }
  return (await res.json()) as { id: string };
}

export interface ManualEvaluationMemberInternshipItem {
  id: string;
  userId: string;
  userHandle: string;
  userDisplayName: string;
  internshipId: string;
  internshipName: string;
  startedAt: string;
  completedAt: string | null;
  status: string;
}

export interface ManualEvaluationTemplatePointItem {
  evaluationPointId: string;
  isRequired: boolean;
  pointName: string;
  pointDescription: string | null;
  categoryId: string;
  categoryName: string;
}

export async function fetchManualEvaluationMemberInternships(): Promise<
  ManualEvaluationMemberInternshipItem[]
> {
  const res = await authFetch('/api/internship-requests/manual-evaluation/member-internships');
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load member internships');
  }
  return (await res.json()) as ManualEvaluationMemberInternshipItem[];
}

export async function fetchManualEvaluationTemplatePoints(
  internshipId: string
): Promise<ManualEvaluationTemplatePointItem[]> {
  const res = await authFetch(
    `/api/internship-requests/manual-evaluation/internships/${internshipId}/evaluation-points`
  );
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Failed to load evaluation points');
  }
  return (await res.json()) as ManualEvaluationTemplatePointItem[];
}

export async function createManualTrainingEvaluation(body: {
  memberInternshipId: string;
  evaluations: Array<{ evaluationPointId: string; stars: number; comment?: string | null }>;
}): Promise<{ id: string }> {
  const res = await authFetch('/api/internship-requests/manual', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({
      memberInternshipId: body.memberInternshipId,
      evaluations: body.evaluations,
    }),
  });
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Manuelle Bewertung konnte nicht gespeichert werden');
  }
  return (await res.json()) as { id: string };
}

export async function completeInternshipRequest(
  id: string,
  evaluations: Array<{ evaluationPointId: string; stars: number; comment?: string | null }>
): Promise<void> {
  const res = await authFetch(`/api/internship-requests/${id}/complete`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({ evaluations }),
  });
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Complete failed');
  }
}

export async function rejectInternshipRequest(id: string, reason?: string): Promise<void> {
  const res = await authFetch(`/api/internship-requests/${id}/reject`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({ reason: reason ?? null }),
  });
  if (!res.ok) {
    if (res.status === 401) throw new Error('Session expired');
    await throwInternshipApiError(res, 'Reject failed');
  }
}
