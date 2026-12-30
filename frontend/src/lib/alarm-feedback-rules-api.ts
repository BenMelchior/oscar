import { authFetch } from "@/lib/auth";

/**
 * Alarm words that request the unit's backup group (Rückmeldung) regardless of the shift status.
 * Matching is exact after trimming / collapsing whitespace, case-insensitive (backend).
 */
export interface AlarmFeedbackRuleUnit {
  id: string;
  name: string;
}

export interface AlarmFeedbackRule {
  id: string;
  keyword: string;
  isActive: boolean;
  units: AlarmFeedbackRuleUnit[];
  createdAt: string;
  updatedAt: string;
}

export const alarmFeedbackRuleKeys = {
  all: ["alarm-feedback-rules"] as const,
};

async function ruleFetch(path: string, init?: RequestInit): Promise<Response> {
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
    if (res.status === 404) throw new Error("Regel nicht gefunden");
    throw new Error("Anfrage fehlgeschlagen");
  }
  return res;
}

export async function fetchAlarmFeedbackRules(): Promise<AlarmFeedbackRule[]> {
  const res = await ruleFetch("/api/admin/alarm-feedback-rules");
  return (await res.json()) as AlarmFeedbackRule[];
}

export async function createAlarmFeedbackRule(payload: {
  keyword: string;
  unitIds: string[];
  isActive?: boolean;
}): Promise<AlarmFeedbackRule> {
  const res = await ruleFetch("/api/admin/alarm-feedback-rules", {
    method: "POST",
    body: JSON.stringify(payload),
  });
  return (await res.json()) as AlarmFeedbackRule;
}

export async function updateAlarmFeedbackRule(
  id: string,
  payload: { keyword?: string; unitIds?: string[]; isActive?: boolean },
): Promise<AlarmFeedbackRule> {
  const res = await ruleFetch(`/api/admin/alarm-feedback-rules/${id}`, {
    method: "PATCH",
    body: JSON.stringify(payload),
  });
  return (await res.json()) as AlarmFeedbackRule;
}

export async function deleteAlarmFeedbackRule(id: string): Promise<void> {
  await ruleFetch(`/api/admin/alarm-feedback-rules/${id}`, {
    method: "DELETE",
  });
}
