import { authFetch } from "@/lib/auth";
import { apiUrl } from "@/lib/calendar-feed";

export type ParticipantState = "present" | "excused" | "absent";
export type SurveyAnswer = "present" | "excused";
export type SurveyState = "not_started" | "open" | "closed";
export type ParticipantSource = "manager" | "survey";
export type ActivityStatusFilter = "all" | "open" | "closed";

export interface ActivityCategory {
  id: string;
  name: string;
  sortOrder: number;
  isActive: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface ActivityGroupOption {
  id: string;
  name: string;
  parentId: string | null;
}

export interface ParticipantCounts {
  present: number;
  excused: number;
  absent: number;
}

export interface ActivityListItem {
  id: string;
  categoryId: string;
  categoryName: string;
  groupId: string;
  groupName: string;
  description: string | null;
  startAt: string;
  endAt: string;
  surveyState: SurveyState;
  surveyOpensAt: string | null;
  surveyClosesAt: string | null;
  closedAt: string | null;
  isMember: boolean;
  myState: ParticipantState | null;
  /** Only for callers with `activities:view_all` / `activities:manage`. */
  counts: ParticipantCounts | null;
}

export interface ActivityParticipant {
  userId: string;
  displayName: string;
  handle: string;
  state: ParticipantState | null;
  source: ParticipantSource | null;
  isMember: boolean;
  updatedAt: string | null;
}

export interface ActivityDetail extends ActivityListItem {
  calendarId: string | null;
  calendarEventUid: string | null;
  surveyOpenedAt: string | null;
  surveyClosedAt: string | null;
  closedByName: string | null;
  createdByName: string | null;
  /** `null` for plain members. */
  participants: ActivityParticipant[] | null;
}

export interface OpenSurveyItem {
  id: string;
  categoryName: string;
  groupName: string;
  description: string | null;
  startAt: string;
  endAt: string;
  surveyClosesAt: string | null;
  myState: ParticipantState | null;
}

export interface SurveyTokenResult {
  activityId: string;
  categoryName: string;
  groupName: string;
  startAt: string;
  endAt: string;
  answer: SurveyAnswer;
  state: ParticipantState;
}

export interface CreateActivityRequest {
  categoryId: string;
  groupId: string;
  description?: string | null;
  startAt: string;
  endAt: string;
  surveyOpensAt?: string | null;
  calendarId?: string | null;
  calendarEventUid?: string | null;
}

/** Absent field = unchanged, `null` = cleared. */
export interface UpdateActivityRequest {
  categoryId?: string;
  groupId?: string;
  description?: string | null;
  startAt?: string;
  endAt?: string;
  surveyOpensAt?: string | null;
  calendarId?: string | null;
  calendarEventUid?: string | null;
}

export interface ActivityListFilters {
  from?: string;
  to?: string;
  groupId?: string;
  categoryId?: string;
  status?: ActivityStatusFilter;
}

export const PARTICIPANT_STATE_LABELS: Record<ParticipantState, string> = {
  present: "Anwesend",
  excused: "Abgemeldet",
  absent: "Abwesend",
};

export const SURVEY_STATE_LABELS: Record<SurveyState, string> = {
  not_started: "Keine Umfrage",
  open: "Umfrage offen",
  closed: "Umfrage beendet",
};

const LOCALE = "de-LU";
const WEEKDAY_SHORT = ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"];

/** "Mi, 12.11.2026 19:00" — mirrors `format_lux_datetime` on the backend. */
export function formatActivityDateTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const date = d.toLocaleDateString(LOCALE, {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  });
  const time = d.toLocaleTimeString(LOCALE, {
    hour: "2-digit",
    minute: "2-digit",
  });
  return `${WEEKDAY_SHORT[d.getDay()]}, ${date} ${time}`;
}

export function formatActivityTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleTimeString(LOCALE, { hour: "2-digit", minute: "2-digit" });
}

/** "{Kategorie} · {Datum}" — there is no title. */
export function activityLabel(a: {
  categoryName: string;
  startAt: string;
}): string {
  return `${a.categoryName} · ${formatActivityDateTime(a.startAt)}`;
}

/** Hierarchical query keys — every variable the queryFn reads is part of the key. */
export const activityKeys = {
  all: ["activities"] as const,
  list: (f: ActivityListFilters) =>
    [
      ...activityKeys.all,
      "list",
      f.from ?? "",
      f.to ?? "",
      f.groupId ?? "",
      f.categoryId ?? "",
      f.status ?? "all",
    ] as const,
  detail: (id: string) => [...activityKeys.all, "detail", id] as const,
  categories: [...["activities"], "categories"] as const,
  groups: [...["activities"], "groups"] as const,
  mySurveys: [...["activities"], "my-surveys"] as const,
};

async function activityFetch(
  path: string,
  init?: RequestInit,
): Promise<Response> {
  const res = await authFetch(path, {
    ...init,
    headers: { "Content-Type": "application/json", ...init?.headers },
  });
  if (!res.ok) {
    if (res.status === 401) throw new Error("Session expired");
    if (res.status === 403) throw new Error("Keine Berechtigung");
    const err = await res.json().catch(() => ({ error: res.statusText }));
    const message = (err as { error?: string }).error;
    if (message) throw new Error(message);
    if (res.status === 404) throw new Error("Aktivität nicht gefunden");
    if (res.status === 409)
      throw new Error("Die Aktion ist in diesem Zustand nicht möglich.");
    throw new Error("Anfrage fehlgeschlagen");
  }
  return res;
}

// --- Categories -------------------------------------------------------------------------------

export async function fetchActivityCategories(): Promise<ActivityCategory[]> {
  const res = await activityFetch("/api/activities/categories");
  return (await res.json()) as ActivityCategory[];
}

export async function createActivityCategory(payload: {
  name: string;
}): Promise<ActivityCategory> {
  const res = await activityFetch("/api/activities/categories", {
    method: "POST",
    body: JSON.stringify(payload),
  });
  return (await res.json()) as ActivityCategory;
}

export async function updateActivityCategory(
  id: string,
  payload: { name?: string; isActive?: boolean; sortOrder?: number },
): Promise<ActivityCategory> {
  const res = await activityFetch(`/api/activities/categories/${id}`, {
    method: "PATCH",
    body: JSON.stringify(payload),
  });
  return (await res.json()) as ActivityCategory;
}

export async function deleteActivityCategory(id: string): Promise<void> {
  await activityFetch(`/api/activities/categories/${id}`, { method: "DELETE" });
}

// --- Groups / surveys -------------------------------------------------------------------------

export async function fetchActivityGroups(): Promise<ActivityGroupOption[]> {
  const res = await activityFetch("/api/activities/groups");
  return (await res.json()) as ActivityGroupOption[];
}

export async function fetchMyOpenSurveys(): Promise<OpenSurveyItem[]> {
  const res = await activityFetch("/api/activities/mine/surveys");
  return (await res.json()) as OpenSurveyItem[];
}

// --- Activities -------------------------------------------------------------------------------

export async function fetchActivities(
  filters: ActivityListFilters,
): Promise<ActivityListItem[]> {
  const params = new URLSearchParams();
  if (filters.from) params.set("from", filters.from);
  if (filters.to) params.set("to", filters.to);
  if (filters.groupId) params.set("groupId", filters.groupId);
  if (filters.categoryId) params.set("categoryId", filters.categoryId);
  if (filters.status) params.set("status", filters.status);
  const query = params.toString();
  const res = await activityFetch(
    `/api/activities${query ? `?${query}` : ""}`,
  );
  return (await res.json()) as ActivityListItem[];
}

export async function fetchActivity(id: string): Promise<ActivityDetail> {
  const res = await activityFetch(`/api/activities/${id}`);
  return (await res.json()) as ActivityDetail;
}

export async function createActivity(
  payload: CreateActivityRequest,
): Promise<ActivityDetail> {
  const res = await activityFetch("/api/activities", {
    method: "POST",
    body: JSON.stringify(payload),
  });
  return (await res.json()) as ActivityDetail;
}

export async function updateActivity(
  id: string,
  payload: UpdateActivityRequest,
): Promise<ActivityDetail> {
  const res = await activityFetch(`/api/activities/${id}`, {
    method: "PATCH",
    body: JSON.stringify(payload),
  });
  return (await res.json()) as ActivityDetail;
}

export async function deleteActivity(id: string): Promise<void> {
  await activityFetch(`/api/activities/${id}`, { method: "DELETE" });
}

export async function setActivityParticipant(
  activityId: string,
  userId: string,
  state: ParticipantState,
): Promise<ActivityParticipant> {
  const res = await activityFetch(
    `/api/activities/${activityId}/participants/${userId}`,
    {
      method: "PUT",
      body: JSON.stringify({ state }),
    },
  );
  return (await res.json()) as ActivityParticipant;
}

export async function removeActivityParticipant(
  activityId: string,
  userId: string,
): Promise<void> {
  await activityFetch(`/api/activities/${activityId}/participants/${userId}`, {
    method: "DELETE",
  });
}

export async function openActivitySurvey(id: string): Promise<ActivityDetail> {
  const res = await activityFetch(`/api/activities/${id}/survey/open`, {
    method: "POST",
  });
  return (await res.json()) as ActivityDetail;
}

export async function closeActivitySurvey(id: string): Promise<ActivityDetail> {
  const res = await activityFetch(`/api/activities/${id}/survey/close`, {
    method: "POST",
  });
  return (await res.json()) as ActivityDetail;
}

export async function respondToActivitySurvey(
  id: string,
  answer: SurveyAnswer,
): Promise<ActivityParticipant> {
  const res = await activityFetch(`/api/activities/${id}/survey/respond`, {
    method: "POST",
    body: JSON.stringify({ answer }),
  });
  return (await res.json()) as ActivityParticipant;
}

export async function closeActivity(id: string): Promise<ActivityDetail> {
  const res = await activityFetch(`/api/activities/${id}/close`, {
    method: "POST",
  });
  return (await res.json()) as ActivityDetail;
}

export async function reopenActivity(id: string): Promise<ActivityDetail> {
  const res = await activityFetch(`/api/activities/${id}/reopen`, {
    method: "POST",
  });
  return (await res.json()) as ActivityDetail;
}

/** One-click mail link; no session needed. */
export async function respondWithSurveyToken(
  token: string,
): Promise<SurveyTokenResult> {
  const res = await fetch(apiUrl("/api/activity-survey/respond"), {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ token }),
  });
  if (!res.ok) {
    const err = await res.json().catch(() => ({ error: res.statusText }));
    const message = (err as { error?: string }).error;
    if (message) throw new Error(message);
    if (res.status === 429)
      throw new Error("Zu viele Anfragen. Bitte später erneut versuchen.");
    throw new Error("Dieser Link ist ungültig oder abgelaufen.");
  }
  return (await res.json()) as SurveyTokenResult;
}
