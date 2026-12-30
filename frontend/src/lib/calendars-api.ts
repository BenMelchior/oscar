import { authFetch } from "@/lib/auth";
import { demoGuardMessage } from "@/lib/instance";

/** Effective access of the current user on a calendar (resolved server-side). */
export type CalendarAccess = "read" | "write" | "manage";
export type CalendarAccessLevel = "read" | "write";
/** Internal calendars live on the CalDAV server; `ical` ones are read-only subscriptions. */
export type CalendarKind = "internal" | "ical";

export interface CalendarListItem {
  id: string;
  name: string;
  description: string | null;
  color: string;
  icon: string;
  kind: CalendarKind;
  access: CalendarAccess;
  /** Always false for `ical` calendars. */
  canWrite: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface CalendarGroupAccessItem {
  groupId: string;
  groupName: string;
  accessLevel: CalendarAccessLevel;
}

export interface CalendarAdminItem {
  id: string;
  name: string;
  description: string | null;
  color: string;
  icon: string;
  kind: CalendarKind;
  url: string | null;
  caldavPath: string | null;
  fetchedAt: string | null;
  lastError: string | null;
  lastErrorAt: string | null;
  createdAt: string;
  updatedAt: string;
  groups: CalendarGroupAccessItem[];
}

export type RecurrenceFreq = "daily" | "weekly" | "monthly" | "yearly";
export type RecurrenceWeekday = "mo" | "tu" | "we" | "th" | "fr" | "sa" | "su";

export interface RecurrenceRule {
  freq: RecurrenceFreq;
  /** 1–99. */
  interval: number;
  /** Weekly only; empty = weekday of the series start. */
  byWeekday: RecurrenceWeekday[];
  /** ISO 8601, inclusive. Mutually exclusive with `count`. */
  until?: string | null;
  /** 1–999. */
  count?: number | null;
}

/** Which occurrences an edit/delete of a series applies to. */
export type EditScope = "this" | "following" | "all";

export interface CalendarEvent {
  /** Unique per instance: the UID for single events, `uid_<occurrence>` for series instances. */
  id: string;
  /** Stored object id — what the event endpoints address. */
  uid: string;
  calendarId: string;
  summary: string;
  description?: string | null;
  location?: string | null;
  startAt: string;
  endAt: string;
  allDay: boolean;
  /** Original start of this occurrence (series only); pass as `occurrenceStart`. */
  recurrenceId?: string | null;
  isRecurring: boolean;
  isException: boolean;
  rrule?: RecurrenceRule | null;
  seriesStart?: string | null;
}

export interface CalendarEventsResponse {
  from: string;
  to: string;
  calendars: CalendarListItem[];
  events: CalendarEvent[];
}

export interface UpsertEventPayload {
  summary: string;
  description?: string | null;
  location?: string | null;
  /** ISO 8601. For all-day events the Luxembourg date of this instant is used. */
  startAt: string;
  /** ISO 8601, exclusive. */
  endAt: string;
  allDay: boolean;
  rrule?: RecurrenceRule | null;
}

export interface EventScopeOptions {
  scope: EditScope;
  /** Required for `this` / `following`: the occurrence's `recurrenceId`. */
  occurrenceStart?: string | null;
}

export interface EventWindow {
  from: string;
  to: string;
}

/** Hierarchical query keys — every variable the queryFn reads is part of the key. */
export const calendarKeys = {
  all: ["calendars"] as const,
  list: () => [...calendarKeys.all, "list"] as const,
  events: (window: EventWindow) =>
    [...calendarKeys.all, "events", window.from, window.to] as const,
  admin: {
    all: ["admin", "calendars"] as const,
    list: () => [...calendarKeys.admin.all, "list"] as const,
  },
};

async function calendarFetch(
  path: string,
  init?: RequestInit,
): Promise<Response> {
  const res = await authFetch(path, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      ...init?.headers,
    },
  });
  if (!res.ok) {
    if (res.status === 401) throw new Error("Session expired");
    if (res.status === 403)
      throw new Error((await demoGuardMessage(res)) ?? "Keine Berechtigung");
    if (res.status === 409)
      throw new Error(
        "Der Termin wurde zwischenzeitlich geändert. Bitte neu laden.",
      );
    if (res.status === 503)
      throw new Error("Kalenderserver ist nicht konfiguriert");
    if (res.status === 502) throw new Error("Kalenderserver nicht erreichbar");
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error((err as { error?: string }).error ?? "Request failed");
  }
  return res;
}

function scopeParams(opts?: EventScopeOptions): string {
  if (!opts) return "";
  const params = new URLSearchParams({ scope: opts.scope });
  if (opts.occurrenceStart) params.set("occurrenceStart", opts.occurrenceStart);
  return `?${params.toString()}`;
}

// ---- User-facing ----

export async function fetchCalendars(): Promise<CalendarListItem[]> {
  const res = await calendarFetch("/api/calendars");
  return (await res.json()) as CalendarListItem[];
}

export async function fetchCalendarEvents(
  window: EventWindow,
): Promise<CalendarEventsResponse> {
  const params = new URLSearchParams({ from: window.from, to: window.to });
  const res = await calendarFetch(`/api/calendars/events?${params.toString()}`);
  return (await res.json()) as CalendarEventsResponse;
}

/** One occurrence of a series (`occurrenceStart` = its `recurrenceId`), or the first instance. */
export async function fetchCalendarEvent(
  calendarId: string,
  uid: string,
  occurrenceStart?: string | null,
): Promise<CalendarEvent> {
  const params = new URLSearchParams();
  if (occurrenceStart) params.set("occurrenceStart", occurrenceStart);
  const query = params.toString();
  const res = await calendarFetch(
    `/api/calendars/${calendarId}/events/${encodeURIComponent(uid)}${query ? `?${query}` : ""}`,
  );
  return (await res.json()) as CalendarEvent;
}

export async function createCalendarEvent(
  calendarId: string,
  payload: UpsertEventPayload,
): Promise<CalendarEvent> {
  const res = await calendarFetch(`/api/calendars/${calendarId}/events`, {
    method: "POST",
    body: JSON.stringify(payload),
  });
  return (await res.json()) as CalendarEvent;
}

export async function updateCalendarEvent(
  calendarId: string,
  uid: string,
  payload: UpsertEventPayload,
  opts: EventScopeOptions = { scope: "all" },
): Promise<CalendarEvent> {
  const res = await calendarFetch(
    `/api/calendars/${calendarId}/events/${encodeURIComponent(uid)}`,
    {
      method: "PUT",
      body: JSON.stringify({
        ...payload,
        scope: opts.scope,
        occurrenceStart: opts.occurrenceStart ?? null,
      }),
    },
  );
  return (await res.json()) as CalendarEvent;
}

export async function deleteCalendarEvent(
  calendarId: string,
  uid: string,
  opts: EventScopeOptions = { scope: "all" },
): Promise<void> {
  await calendarFetch(
    `/api/calendars/${calendarId}/events/${encodeURIComponent(uid)}${scopeParams(opts)}`,
    { method: "DELETE" },
  );
}

// ---- Admin (calendars:manage) ----

export interface CreateCalendarPayload {
  name: string;
  description?: string | null;
  color?: string;
  icon?: string;
  kind: CalendarKind;
  /** Required for `ical`. */
  url?: string;
}

export interface UpdateCalendarPayload {
  name?: string;
  description?: string | null;
  color?: string;
  icon?: string;
  url?: string;
}

export async function listCalendarsAdmin(): Promise<CalendarAdminItem[]> {
  const res = await calendarFetch("/api/admin/calendars");
  return (await res.json()) as CalendarAdminItem[];
}

export async function createCalendar(
  payload: CreateCalendarPayload,
): Promise<CalendarAdminItem> {
  const res = await calendarFetch("/api/admin/calendars", {
    method: "POST",
    body: JSON.stringify(payload),
  });
  return (await res.json()) as CalendarAdminItem;
}

export async function updateCalendar(
  id: string,
  payload: UpdateCalendarPayload,
): Promise<CalendarAdminItem> {
  const res = await calendarFetch(`/api/admin/calendars/${id}`, {
    method: "PATCH",
    body: JSON.stringify(payload),
  });
  return (await res.json()) as CalendarAdminItem;
}

export async function deleteCalendar(id: string): Promise<void> {
  await calendarFetch(`/api/admin/calendars/${id}`, { method: "DELETE" });
}

/** Re-fetch an external calendar now; the returned item carries `fetchedAt` / `lastError`. */
export async function refreshCalendar(id: string): Promise<CalendarAdminItem> {
  const res = await calendarFetch(`/api/admin/calendars/${id}/refresh`, {
    method: "POST",
  });
  return (await res.json()) as CalendarAdminItem;
}

export async function setCalendarAccess(
  id: string,
  groups: Array<{ groupId: string; accessLevel: CalendarAccessLevel }>,
): Promise<CalendarAdminItem> {
  const res = await calendarFetch(`/api/admin/calendars/${id}/access`, {
    method: "PUT",
    body: JSON.stringify({ groups }),
  });
  return (await res.json()) as CalendarAdminItem;
}
