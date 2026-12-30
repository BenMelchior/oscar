import type { RosterAssignment, ShiftListItem } from '@/lib/api';

/** Same team: positions and assigned handles match (order-independent). */
export function sameRosterTeam(a: RosterAssignment[], b: RosterAssignment[]): boolean {
  const fp = (assignments: RosterAssignment[]) =>
    [...assignments]
      .map((x) => `${x.positionName}\0${x.userHandle ?? ''}`)
      .sort()
      .join('|');
  return fp(a) === fp(b);
}

/** One table row after merging consecutive segments with identical team inside a block. */
export type MergedBlockRow = {
  startAt: string;
  endAt: string;
  status: string;
  assignments: RosterAssignment[];
  rowKey: string;
  /** Underlying roster_shift ids merged into this row (for selection / API). */
  shiftIds: string[];
};

/**
 * Within one unit block (already time-contiguous), merge adjacent segments that share the same team
 * and chain in time (next start <= current merged end).
 */
export function mergeSameTeamContiguousRows(segments: ShiftListItem[]): MergedBlockRow[] {
  if (segments.length === 0) return [];
  const sorted = [...segments].sort(
    (a, b) => new Date(a.shift.startAt).getTime() - new Date(b.shift.startAt).getTime()
  );

  const now = Date.now();
  const coversNow = (start: string, end: string) => {
    const t0 = new Date(start).getTime();
    const t1 = new Date(end).getTime();
    return now >= t0 && now < t1;
  };

  const out: MergedBlockRow[] = [];
  let cur = {
    startAt: sorted[0].shift.startAt,
    endAt: sorted[0].shift.endAt,
    status: sorted[0].shift.status,
    assignments: sorted[0].shift.assignments,
    ids: [sorted[0].shift.id],
  };

  for (let i = 1; i < sorted.length; i++) {
    const seg = sorted[i];
    const startT = new Date(seg.shift.startAt).getTime();
    const curEndT = new Date(cur.endAt).getTime();
    const contiguous = startT <= curEndT;
    const sameTeam = sameRosterTeam(cur.assignments, seg.shift.assignments);

    if (contiguous && sameTeam) {
      const segEndT = new Date(seg.shift.endAt).getTime();
      if (segEndT > curEndT) {
        cur.endAt = seg.shift.endAt;
      }
      cur.ids.push(seg.shift.id);
      if (coversNow(seg.shift.startAt, seg.shift.endAt)) {
        cur.status = seg.shift.status;
      }
    } else {
      out.push({
        startAt: cur.startAt,
        endAt: cur.endAt,
        status: cur.status,
        assignments: cur.assignments,
        rowKey: cur.ids.join('-'),
        shiftIds: [...cur.ids],
      });
      cur = {
        startAt: seg.shift.startAt,
        endAt: seg.shift.endAt,
        status: seg.shift.status,
        assignments: seg.shift.assignments,
        ids: [seg.shift.id],
      };
    }
  }
  out.push({
    startAt: cur.startAt,
    endAt: cur.endAt,
    status: cur.status,
    assignments: cur.assignments,
    rowKey: cur.ids.join('-'),
    shiftIds: [...cur.ids],
  });
  return out;
}

/** Shifts on the same unit that are contiguous in time (next starts no later than previous ends). */
export type ShiftContiguousBlock = {
  unit: ShiftListItem['unit'];
  segments: ShiftListItem[];
};

/**
 * Sorts by shift start, then groups into blocks: new block on unit change or time gap
 * (next shift starts after previous shift ends).
 */
export function groupContiguousShiftBlocks(items: ShiftListItem[]): ShiftContiguousBlock[] {
  const sorted = [...items].sort(
    (a, b) => new Date(a.shift.startAt).getTime() - new Date(b.shift.startAt).getTime()
  );
  const blocks: ShiftContiguousBlock[] = [];
  for (const item of sorted) {
    const block = blocks[blocks.length - 1];
    const last = block?.segments[block.segments.length - 1];
    const contiguous =
      block &&
      block.unit.id === item.unit.id &&
      last != null &&
      new Date(item.shift.startAt).getTime() <= new Date(last.shift.endAt).getTime();
    if (contiguous && block) {
      block.segments.push(item);
    } else {
      blocks.push({ unit: item.unit, segments: [item] });
    }
  }
  return blocks;
}

/** Local calendar day equality for shift headings. */
export function sameLocalCalendarDay(isoA: string, isoB: string): boolean {
  const a = new Date(isoA);
  const b = new Date(isoB);
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

/** Weekday + date for day subheadings (local calendar). */
export function formatShiftDayHeading(iso: string): string {
  return new Date(iso).toLocaleDateString('de-DE', {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    year: 'numeric',
  });
}

/** Earliest shift start in the block (for day grouping). */
export function blockCalendarAnchorIso(block: ShiftContiguousBlock): string {
  let min = block.segments[0].shift.startAt;
  for (let i = 1; i < block.segments.length; i++) {
    const s = block.segments[i].shift.startAt;
    if (new Date(s).getTime() < new Date(min).getTime()) min = s;
  }
  return min;
}

/** Newest activity first (today → past): by latest segment start in each block, descending. */
export function sortShiftBlocksNewestFirst(blocks: ShiftContiguousBlock[]): ShiftContiguousBlock[] {
  return [...blocks].sort((a, b) => {
    const ta = Math.max(...a.segments.map((s) => new Date(s.shift.startAt).getTime()));
    const tb = Math.max(...b.segments.map((s) => new Date(s.shift.startAt).getTime()));
    return tb - ta;
  });
}

/** Earliest first: by earliest segment start in each block, ascending. */
export function sortShiftBlocksEarliestFirst(blocks: ShiftContiguousBlock[]): ShiftContiguousBlock[] {
  return [...blocks].sort((a, b) => {
    const ta = Math.min(...a.segments.map((s) => new Date(s.shift.startAt).getTime()));
    const tb = Math.min(...b.segments.map((s) => new Date(s.shift.startAt).getTime()));
    return ta - tb;
  });
}

/** Same multiset of ids (row toggle payloads may match segment order). */
function rowShiftIdsMatchRow(a: string[], b: MergedBlockRow): boolean {
  if (a.length !== b.shiftIds.length) return false;
  const s = new Set(b.shiftIds);
  return a.every((id) => s.has(id));
}

function rowSetFromRange(rows: MergedBlockRow[], from: number, to: number): Set<string> {
  const out = new Set<string>();
  for (let i = from; i <= to; i++) rows[i].shiftIds.forEach((id) => out.add(id));
  return out;
}

/** Longest contiguous index run; tie → smaller start index. */
function longestContiguousRun(indices: number[]): { start: number; end: number } | null {
  if (indices.length === 0) return null;
  const sorted = [...new Set(indices)].sort((a, b) => a - b);
  let bestStart = sorted[0];
  let bestEnd = sorted[0];
  let curStart = sorted[0];
  let curEnd = sorted[0];
  const better = (s1: number, e1: number, s2: number, e2: number) => {
    const len1 = e1 - s1;
    const len2 = e2 - s2;
    if (len1 > len2) return true;
    if (len1 < len2) return false;
    return s1 < s2;
  };
  for (let i = 1; i < sorted.length; i++) {
    if (sorted[i] === curEnd + 1) {
      curEnd = sorted[i];
    } else {
      if (better(curStart, curEnd, bestStart, bestEnd)) {
        bestStart = curStart;
        bestEnd = curEnd;
      }
      curStart = sorted[i];
      curEnd = sorted[i];
    }
  }
  if (better(curStart, curEnd, bestStart, bestEnd)) {
    bestStart = curStart;
    bestEnd = curEnd;
  }
  return { start: bestStart, end: bestEnd };
}

function fullRowIndices(selected: Set<string>, rows: MergedBlockRow[]): number[] {
  const out: number[] = [];
  for (let i = 0; i < rows.length; i++) {
    if (rows[i].shiftIds.every((id) => selected.has(id))) out.push(i);
  }
  return out;
}

function indicesFormContiguousInterval(indices: number[]): boolean {
  if (indices.length === 0) return true;
  const sorted = [...indices].sort((a, b) => a - b);
  for (let i = 1; i < sorted.length; i++) {
    if (sorted[i] !== sorted[i - 1] + 1) return false;
  }
  return true;
}

/**
 * Internship-style selection: at most one time-contiguous run of merged rows within one
 * `ShiftContiguousBlock`. Selecting another block clears the previous selection; gaps collapse
 * to the longest remaining contiguous run.
 */
export function toggleContiguousBlockRowSelection(
  block: ShiftContiguousBlock,
  toggledRowShiftIds: string[],
  selected: Set<string>
): Set<string> {
  const blockIdSet = new Set(block.segments.map((s) => s.shift.id));
  const rows = mergeSameTeamContiguousRows(block.segments);
  const k = rows.findIndex((r) => rowShiftIdsMatchRow(toggledRowShiftIds, r));
  if (k < 0) return selected;

  const allOn = toggledRowShiftIds.every((id) => selected.has(id));

  if (allOn) {
    const next = new Set(selected);
    toggledRowShiftIds.forEach((id) => next.delete(id));
    const trimmed = new Set([...next].filter((id) => blockIdSet.has(id)));
    const full = fullRowIndices(trimmed, rows);
    if (full.length === 0) {
      const cleared = new Set(next);
      blockIdSet.forEach((id) => cleared.delete(id));
      return cleared;
    }
    if (indicesFormContiguousInterval(full)) {
      const sorted = [...full].sort((a, b) => a - b);
      return rowSetFromRange(rows, sorted[0], sorted[sorted.length - 1]);
    }
    const run = longestContiguousRun(full);
    if (!run) return new Set();
    return rowSetFromRange(rows, run.start, run.end);
  }

  const hasOutside = [...selected].some((id) => !blockIdSet.has(id));
  if (hasOutside) {
    return new Set(toggledRowShiftIds);
  }

  const full = fullRowIndices(selected, rows);
  if (full.length === 0) {
    return new Set(toggledRowShiftIds);
  }

  if (!indicesFormContiguousInterval(full)) {
    return new Set(toggledRowShiftIds);
  }

  const sorted = [...full].sort((a, b) => a - b);
  const i0 = sorted[0];
  const i1 = sorted[sorted.length - 1];

  if (k >= i0 && k <= i1) {
    return selected;
  }
  if (k === i0 - 1 || k === i1 + 1) {
    return rowSetFromRange(rows, Math.min(k, i0), Math.max(k, i1));
  }
  return new Set(toggledRowShiftIds);
}

/** Select all shifts in the block, or clear this block if already fully selected. Replaces selection from other blocks when selecting all. */
export function toggleEntireBlockSelection(
  block: ShiftContiguousBlock,
  selected: Set<string>
): Set<string> {
  const ids = block.segments.map((s) => s.shift.id);
  if (ids.length === 0) return selected;
  const allOn = ids.every((id) => selected.has(id));
  if (allOn) {
    const next = new Set(selected);
    ids.forEach((id) => next.delete(id));
    return next;
  }
  return new Set(ids);
}

/** Total duration of all shift segments in milliseconds. */
export function totalShiftDurationMs(segments: ShiftListItem[]): number {
  return segments.reduce((sum, item) => {
    const start = new Date(item.shift.startAt).getTime();
    const end = new Date(item.shift.endAt).getTime();
    if (!Number.isFinite(start) || !Number.isFinite(end) || end <= start) {
      return sum;
    }
    return sum + (end - start);
  }, 0);
}

/** Human-readable duration from total minutes (e.g. "12 Std. 30 Min."). */
export function formatTotalMinutes(totalMinutes: number): string {
  const rounded = Math.max(0, Math.round(totalMinutes));
  const hours = Math.floor(rounded / 60);
  const minutes = rounded % 60;
  if (hours === 0) return `${minutes} Min.`;
  if (minutes === 0) return `${hours} Std.`;
  return `${hours} Std. ${minutes} Min.`;
}

/** Human-readable total hours for a set of shifts (e.g. "12 Std. 30 Min."). */
export function formatTotalShiftHours(segments: ShiftListItem[]): string {
  return formatTotalMinutes(totalShiftDurationMs(segments) / (1000 * 60));
}

/** Human-readable total hours from shift start/end timestamps. */
export function formatTotalHoursFromShiftRanges(
  shifts: Array<{ startAt: string; endAt: string }>
): string {
  const totalMs = shifts.reduce((sum, shift) => {
    const start = new Date(shift.startAt).getTime();
    const end = new Date(shift.endAt).getTime();
    if (!Number.isFinite(start) || !Number.isFinite(end) || end <= start) {
      return sum;
    }
    return sum + (end - start);
  }, 0);
  return formatTotalMinutes(totalMs / (1000 * 60));
}

export function positionColumnsForBlock(
  segments: ShiftListItem[]
): { name: string; order: number }[] {
  const orderByName = new Map<string, number>();
  for (const seg of segments) {
    for (const a of seg.shift.assignments) {
      const prev = orderByName.get(a.positionName);
      if (prev === undefined || a.positionOrder < prev) {
        orderByName.set(a.positionName, a.positionOrder);
      }
    }
  }
  return [...orderByName.entries()]
    .map(([name, order]) => ({ name, order }))
    .sort((a, b) => a.order - b.order || a.name.localeCompare(b.name));
}
