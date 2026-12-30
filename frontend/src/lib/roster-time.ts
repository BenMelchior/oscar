import { useEffect, useState } from 'react';

export function isCurrentShift(
  shift: { startAt: string; endAt: string },
  now: Date
): boolean {
  const t = now.getTime();
  return new Date(shift.startAt).getTime() <= t && t <= new Date(shift.endAt).getTime();
}

/** Match backend `kiosk_shift_anchor_index`: current shift, else next upcoming, else last. */
export function kioskAnchorShiftIndex(
  shifts: { startAt: string; endAt: string }[],
  now: Date
): number {
  if (shifts.length === 0) return 0;
  const t = now.getTime();
  const currentIdx = shifts.findIndex(
    (s) => new Date(s.startAt).getTime() <= t && t <= new Date(s.endAt).getTime()
  );
  if (currentIdx >= 0) return currentIdx;
  const upcomingIdx = shifts.findIndex((s) => new Date(s.startAt).getTime() > t);
  if (upcomingIdx >= 0) return upcomingIdx;
  return shifts.length - 1;
}

/** Re-render on an interval so kiosk clock and "current" row stay accurate without polling. */
export function useNowTick(intervalMs: number): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), intervalMs);
    return () => window.clearInterval(id);
  }, [intervalMs]);
  return now;
}
