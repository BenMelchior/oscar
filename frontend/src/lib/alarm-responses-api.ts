import type { QueryClient } from "@tanstack/react-query";

import { authFetch } from "@/lib/auth";

// Mirrors `backend/src/services/alarm_responses.rs` and the handlers in
// `backend/src/handlers/alarms.rs` (alarm responses / Rückmeldung).

export type AlarmResponseAnswer = "coming" | "coming_later" | "not_coming";
export type RespondentRole = "on_duty" | "backup";

export const ALARM_RESPONSE_ANSWER_LABELS: Record<AlarmResponseAnswer, string> =
  {
    coming: "Ich komme",
    coming_later: "Komme später (>20 Min.)",
    not_coming: "Ich komme nicht",
  };

/** Short labels of the answer buttons (overlay, dashboard box). */
export const ALARM_RESPONSE_BUTTON_LABELS: Record<AlarmResponseAnswer, string> =
  {
    coming: "Komme",
    coming_later: "Komme später",
    not_coming: "Komme nicht",
  };

export const RESPONDENT_ROLE_LABELS: Record<RespondentRole, string> = {
  on_duty: "Schicht",
  backup: "Alarmgruppe",
};

export interface AlarmResponseAlarm {
  alarmId: string;
  incidentNumber: string;
  keyword: string | null;
  resourceCalled: string | null;
  unitName: string | null;
  shiftStatus: string | null;
  alarmDatetime: string | null;
  respondUntil: string;
  backupRequestedAt: string | null;
}

/** The caller's own view of an alarm they were asked to respond to. */
export interface AlarmResponseContext {
  alarm: AlarmResponseAlarm;
  role: "backup";
  isOpen: boolean;
  myAnswer: AlarmResponseAnswer | null;
  respondedAt: string | null;
}

export interface AlarmResponder {
  userId: string;
  displayName: string;
  handle: string;
  role: RespondentRole;
  respondedAt: string | null;
}

export interface AlarmResponseCounts {
  coming: number;
  comingLater: number;
  notComing: number;
  noAnswer: number;
  eligible: number;
}

export interface AlarmResponsesSummary {
  alarmId: string;
  respondUntil: string;
  isOpen: boolean;
  backupRequestedAt: string | null;
  backupGroupName: string | null;
  /** A response round was started for this alarm (open or closed). */
  hasRound: boolean;
  /** On-duty crew outside the alarm group first (no timestamp), then backup members who answered "coming". */
  coming: AlarmResponder[];
  comingLater: AlarmResponder[];
  notComing: AlarmResponder[];
  counts: AlarmResponseCounts;
}

export type PendingAlarmResponse = AlarmResponseAlarm & {
  role: "backup";
  myAnswer: AlarmResponseAnswer | null;
  respondedAt: string | null;
  counts: AlarmResponseCounts;
};

export interface AlarmResponseRate {
  answered: number;
  eligible: number;
  percent: number;
}

/** Answers ÷ eligible; the on-duty crew counts as answered ("coming"). */
export function responseRate(counts: AlarmResponseCounts): AlarmResponseRate {
  const answered = counts.eligible - counts.noAnswer;
  const percent =
    counts.eligible === 0 ? 0 : Math.round((answered * 100) / counts.eligible);
  return { answered, eligible: counts.eligible, percent };
}

/** Hierarchical query keys — every variable the queryFn reads is part of the key. */
export const alarmResponseKeys = {
  all: ["alarm-responses"] as const,
  summary: (alarmId: string) =>
    [...alarmResponseKeys.all, "summary", alarmId] as const,
  mine: (alarmId: string) =>
    [...alarmResponseKeys.all, "mine", alarmId] as const,
  pending: [...["alarm-responses"], "pending"] as const,
  /** Every open round of the caller, answered or not (`includeAnswered=true`). */
  open: [...["alarm-responses"], "open"] as const,
};

/** A failed alarm-response request; `status` lets callers tell a closed window (409) apart. */
export class AlarmResponseError extends Error {
  readonly status: number;

  constructor(message: string, status: number) {
    super(message);
    this.name = "AlarmResponseError";
    this.status = status;
  }
}

async function alarmResponseFetch(
  path: string,
  init?: RequestInit,
): Promise<Response> {
  const res = await authFetch(path, {
    ...init,
    headers: { "Content-Type": "application/json", ...init?.headers },
  });
  if (!res.ok) {
    if (res.status === 401)
      throw new AlarmResponseError("Session expired", res.status);
    const err = await res.json().catch(() => ({ error: res.statusText }));
    const message = (err as { error?: string }).error;
    if (message) throw new AlarmResponseError(message, res.status);
    if (res.status === 403)
      throw new AlarmResponseError("Keine Berechtigung", res.status);
    if (res.status === 404)
      throw new AlarmResponseError("Einsatz nicht gefunden", res.status);
    if (res.status === 409)
      throw new AlarmResponseError(
        "Die Rückmeldefrist ist abgelaufen",
        res.status,
      );
    throw new AlarmResponseError("Anfrage fehlgeschlagen", res.status);
  }
  return res;
}

/** Who is coming — `alarms:view_details`, or answered "coming" / "coming later". */
export async function fetchAlarmResponses(
  alarmId: string,
): Promise<AlarmResponsesSummary> {
  const res = await alarmResponseFetch(
    `/api/alarms/${encodeURIComponent(alarmId)}/responses`,
  );
  return (await res.json()) as AlarmResponsesSummary;
}

/**
 * The caller's own answer. `null` when they are not an eligible backup member (403), so the
 * answer card can simply stay hidden.
 */
export async function fetchMyAlarmResponse(
  alarmId: string,
): Promise<AlarmResponseContext | null> {
  const res = await authFetch(
    `/api/alarms/${encodeURIComponent(alarmId)}/responses/me`,
  );
  if (res.status === 403) return null;
  if (!res.ok) {
    if (res.status === 401) throw new Error("Session expired");
    if (res.status === 404) throw new Error("Einsatz nicht gefunden");
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error(
      (err as { error?: string }).error ?? "Anfrage fehlgeschlagen",
    );
  }
  return (await res.json()) as AlarmResponseContext;
}

export async function submitAlarmResponse(
  alarmId: string,
  answer: AlarmResponseAnswer,
): Promise<AlarmResponseContext> {
  const res = await alarmResponseFetch(
    `/api/alarms/${encodeURIComponent(alarmId)}/responses/me`,
    { method: "PUT", body: JSON.stringify({ answer }) },
  );
  return (await res.json()) as AlarmResponseContext;
}

/** Open rounds the caller is asked in, newest first; only unanswered ones by default. */
export async function fetchPendingAlarmResponses({
  includeAnswered = false,
}: { includeAnswered?: boolean } = {}): Promise<PendingAlarmResponse[]> {
  const res = await alarmResponseFetch(
    includeAnswered
      ? "/api/alarms/pending-responses?includeAnswered=true"
      : "/api/alarms/pending-responses",
  );
  const body = (await res.json()) as { items: PendingAlarmResponse[] };
  return body.items;
}

/**
 * After a stored answer: patch it into the open-rounds list right away (so the overlay closes
 * without waiting for the refetch), then refetch everything the answer affects — the counts and,
 * because "coming" grants detail access and "not coming" revokes it, the alarm lists and the
 * detail page.
 */
export function applyAlarmResponse(
  queryClient: QueryClient,
  context: AlarmResponseContext,
): void {
  const alarmId = context.alarm.alarmId;
  queryClient.setQueryData<PendingAlarmResponse[]>(
    alarmResponseKeys.open,
    (items) =>
      items?.map((item) =>
        item.alarmId === alarmId
          ? {
              ...item,
              myAnswer: context.myAnswer,
              respondedAt: context.respondedAt,
            }
          : item,
      ),
  );
  void queryClient.invalidateQueries({ queryKey: alarmResponseKeys.all });
  void queryClient.invalidateQueries({ queryKey: ["intervention-detail", alarmId] });
  void queryClient.invalidateQueries({ queryKey: ["interventions"] });
  void queryClient.invalidateQueries({ queryKey: ["recent-interventions"] });
}

const LOCALE = "de-LU";

/** "Mo, 12.10.2026 13:05" */
export function formatAlarmResponseDateTime(iso: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleString(LOCALE, {
    weekday: "short",
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** "13:05" */
export function formatAlarmResponseTime(iso: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleTimeString(LOCALE, { hour: "2-digit", minute: "2-digit" });
}
