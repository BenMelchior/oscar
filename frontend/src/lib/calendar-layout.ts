/**
 * Pure layout math for the week and month views: which day column an event falls in, how
 * overlapping events share a column, and which chips a month cell shows.
 */
import type { CalendarEvent } from "@/lib/calendars-api";
import {
  MINUTES_PER_DAY,
  addDays,
  isSameDay,
  minutesOfDay,
  spansWholeDay,
  startOfDay,
} from "@/lib/calendar-dates";

/** A timed event clipped to one day column of the week grid. */
export interface TimedSegment {
  event: CalendarEvent;
  /** 0 = Monday … 6 = Sunday. */
  dayIndex: number;
  startMin: number;
  endMin: number;
}

export interface PositionedSegment extends TimedSegment {
  /** Column inside its overlap cluster, and the cluster width. */
  col: number;
  cols: number;
}

/** An all-day (or multi-day) event as a bar across day columns, inclusive indices. */
export interface AllDaySpan {
  event: CalendarEvent;
  fromDay: number;
  toDay: number;
  /** Row in the all-day area, assigned so bars never overlap. */
  lane: number;
}

function dayIndexOf(d: Date, weekStart: Date): number {
  // Round, not floor: after a spring DST switch two local midnights are n days minus one hour apart.
  return Math.round((startOfDay(d).getTime() - weekStart.getTime()) / 86_400_000);
}

/** Split the week's events into timed segments (per day) and all-day spans. */
export function splitWeekEvents(
  events: CalendarEvent[],
  weekStart: Date,
): { timed: TimedSegment[]; allDay: AllDaySpan[] } {
  const timed: TimedSegment[] = [];
  const spans: Omit<AllDaySpan, "lane">[] = [];
  const weekEnd = addDays(weekStart, 7);

  for (const event of events) {
    const start = new Date(event.startAt);
    const end = new Date(event.endAt);
    if (end <= weekStart || start >= weekEnd) continue;

    if (spansWholeDay(event)) {
      // Exclusive end: the last covered day is the day before `end` (for midnight ends).
      const lastInstant = new Date(end.getTime() - 1);
      spans.push({
        event,
        fromDay: Math.max(0, dayIndexOf(start, weekStart)),
        toDay: Math.min(6, dayIndexOf(lastInstant, weekStart)),
      });
      continue;
    }

    const dayIndex = dayIndexOf(start, weekStart);
    if (dayIndex < 0 || dayIndex > 6) continue;
    const startMin = minutesOfDay(start);
    const endMin = isSameDay(start, end)
      ? Math.max(startMin + 15, minutesOfDay(end))
      : MINUTES_PER_DAY;
    timed.push({
      event,
      dayIndex,
      startMin,
      endMin: Math.min(endMin, MINUTES_PER_DAY),
    });
  }

  spans.sort(
    (a, b) =>
      a.fromDay - b.fromDay ||
      b.toDay - a.toDay ||
      a.event.summary.localeCompare(b.event.summary),
  );
  const laneEnds: number[] = [];
  const allDay: AllDaySpan[] = spans.map((s) => {
    let lane = laneEnds.findIndex((end) => end < s.fromDay);
    if (lane === -1) {
      lane = laneEnds.length;
      laneEnds.push(s.toDay);
    } else {
      laneEnds[lane] = s.toDay;
    }
    return { ...s, lane };
  });

  return { timed, allDay };
}

/**
 * Assign side-by-side columns to overlapping segments of one day. Segments are grouped into
 * clusters of transitively overlapping intervals; inside a cluster each segment takes the first
 * column that is free at its start, and every segment of the cluster shares the cluster width.
 */
export function layoutColumns(segments: TimedSegment[]): PositionedSegment[] {
  const sorted = [...segments].sort(
    (a, b) =>
      a.startMin - b.startMin ||
      b.endMin - b.startMin - (a.endMin - a.startMin),
  );
  const out: PositionedSegment[] = [];
  let cluster: PositionedSegment[] = [];
  let columnEnds: number[] = [];
  let clusterEnd = -1;

  const flush = () => {
    const cols = columnEnds.length;
    for (const seg of cluster) out.push({ ...seg, cols });
    cluster = [];
    columnEnds = [];
  };

  for (const seg of sorted) {
    if (cluster.length > 0 && seg.startMin >= clusterEnd) flush();
    let col = columnEnds.findIndex((end) => end <= seg.startMin);
    if (col === -1) {
      col = columnEnds.length;
      columnEnds.push(seg.endMin);
    } else {
      columnEnds[col] = seg.endMin;
    }
    cluster.push({ ...seg, col, cols: 0 });
    clusterEnd = Math.max(clusterEnd, seg.endMin);
  }
  flush();
  return out;
}

/** Events shown in each month cell: whole-day events first, then by start time. */
export function monthCells(
  events: CalendarEvent[],
  days: Date[],
): CalendarEvent[][] {
  const cells: CalendarEvent[][] = days.map(() => []);
  if (days.length === 0) return cells;
  const gridStart = days[0];
  for (const event of events) {
    const start = new Date(event.startAt);
    const end = new Date(event.endAt);
    const lastInstant = new Date(Math.max(start.getTime(), end.getTime() - 1));
    const first = Math.max(0, dayIndexOf(start, gridStart));
    const last = Math.min(days.length - 1, dayIndexOf(lastInstant, gridStart));
    for (let i = first; i <= last; i++) cells[i].push(event);
  }
  for (const cell of cells) {
    cell.sort((a, b) => {
      const wa = spansWholeDay(a) ? 0 : 1;
      const wb = spansWholeDay(b) ? 0 : 1;
      return (
        wa - wb ||
        a.startAt.localeCompare(b.startAt) ||
        a.summary.localeCompare(b.summary)
      );
    });
  }
  return cells;
}

/** Events of each day of a week (for the stacked mobile layout), sorted like month cells. */
export function dayLists(
  events: CalendarEvent[],
  days: Date[],
): CalendarEvent[][] {
  return monthCells(events, days);
}
