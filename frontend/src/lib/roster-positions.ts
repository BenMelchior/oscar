import type { RosterAssignment, RosterShift } from "@/lib/api";

/** "Max Muster" → "MUSTER M." — the kiosk's compact name format. */
export function abbreviateName(displayName: string): string {
  const parts = displayName.trim().split(/\s+/);
  if (parts.length === 0) return "";
  if (parts.length === 1) return parts[0].toUpperCase();
  const firstInitial = parts[0].charAt(0).toUpperCase();
  const surname = parts.slice(1).join(" ").toUpperCase();
  return `${surname} ${firstInitial}.`;
}

/** Position names across all shifts, ordered by their lowest `positionOrder`. */
export function positionColumnsForShifts(shifts: RosterShift[]): string[] {
  const orderByName = new Map<string, number>();
  for (const s of shifts) {
    for (const a of s.assignments) {
      const prev = orderByName.get(a.positionName);
      if (prev === undefined || a.positionOrder < prev) {
        orderByName.set(a.positionName, a.positionOrder);
      }
    }
  }
  return [...orderByName.entries()]
    .sort((x, y) => x[1] - y[1] || x[0].localeCompare(y[0]))
    .map(([name]) => name);
}

export function assignmentForPosition(
  shift: RosterShift,
  positionName: string,
): RosterAssignment | undefined {
  return shift.assignments.find((a) => a.positionName === positionName);
}
