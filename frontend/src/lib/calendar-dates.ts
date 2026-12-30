/**
 * Date helpers for the calendar views. Everything is browser-local time; the backend stores UTC
 * instants and resolves all-day events to Luxembourg dates.
 */
import type { CalendarEvent } from "@/lib/calendars-api";

export type CalendarView = "week" | "month";

export interface CalendarsSearch {
  view: CalendarView;
  /** `YYYY-MM-DD` anchor; empty = today. */
  date: string;
}

/** `validateSearch` for `/calendars`. */
export function validateCalendarsSearch(search: Record<string, unknown>): CalendarsSearch {
  return {
    view: search.view === "month" ? "month" : "week",
    date: typeof search.date === "string" && parseDateKey(search.date) ? search.date : "",
  };
}

export const MINUTES_PER_DAY = 24 * 60;
export const WEEKDAY_SHORT = [
  "Mo",
  "Di",
  "Mi",
  "Do",
  "Fr",
  "Sa",
  "So",
] as const;
const LOCALE = "de-LU";

export function startOfDay(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

/** Monday of the week containing `d`. */
export function startOfWeek(d: Date): Date {
  const day = startOfDay(d);
  const offset = (day.getDay() + 6) % 7;
  day.setDate(day.getDate() - offset);
  return day;
}

export function startOfMonth(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), 1);
}

export function addDays(d: Date, days: number): Date {
  const next = new Date(d);
  next.setDate(next.getDate() + days);
  return next;
}

export function addMonths(d: Date, months: number): Date {
  return new Date(d.getFullYear(), d.getMonth() + months, 1);
}

export function isSameDay(a: Date, b: Date): boolean {
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

export function pad(n: number): string {
  return n.toString().padStart(2, "0");
}

/** `YYYY-MM-DD` of a local date — the URL form of a calendar anchor. */
export function toDateKey(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** Local midnight of a `YYYY-MM-DD` key; `null` when malformed. */
export function parseDateKey(key: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(key);
  if (!m) return null;
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return Number.isNaN(d.getTime()) ? null : d;
}

/** The 7 days of the week starting at `monday`. */
export function weekDays(monday: Date): Date[] {
  return Array.from({ length: 7 }, (_, i) => addDays(monday, i));
}

/** 42 days (6 Monday-first rows) covering the month of `anchor`. */
export function monthGridDays(anchor: Date): Date[] {
  const first = startOfWeek(startOfMonth(anchor));
  return Array.from({ length: 42 }, (_, i) => addDays(first, i));
}

/** `YYYY-MM-DDTHH:mm` in local time for `<input type="datetime-local">`. */
export function toDateTimeInput(d: Date): string {
  return `${toDateKey(d)}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** `YYYY-MM-DD` in local time for `<input type="date">`. */
export function toDateInput(d: Date): string {
  return toDateKey(d);
}

/** Noon local time of a `YYYY-MM-DD` value — safely inside the intended day in every zone. */
export function dateInputToNoonIso(value: string): string | null {
  const d = parseDateKey(value);
  if (!d) return null;
  d.setHours(12, 0, 0, 0);
  return d.toISOString();
}

/** End of the local day of a `YYYY-MM-DD` value (23:59:59). */
export function dateInputToEndOfDayIso(value: string): string | null {
  const d = parseDateKey(value);
  if (!d) return null;
  d.setHours(23, 59, 59, 0);
  return d.toISOString();
}

export function dateTimeInputToIso(value: string): string | null {
  if (!value) return null;
  const d = new Date(value);
  return Number.isNaN(d.getTime()) ? null : d.toISOString();
}

/** Minutes since local midnight of `d`'s day. */
export function minutesOfDay(d: Date): number {
  return d.getHours() * 60 + d.getMinutes();
}

export function formatTime(d: Date): string {
  return d.toLocaleTimeString(LOCALE, { hour: "2-digit", minute: "2-digit" });
}

export function formatShortDate(d: Date): string {
  return d.toLocaleDateString(LOCALE, { day: "2-digit", month: "2-digit" });
}

export function formatLongDate(d: Date): string {
  return d.toLocaleDateString(LOCALE, {
    weekday: "long",
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  });
}

export function formatDayHeading(d: Date): string {
  const label = d.toLocaleDateString(LOCALE, {
    weekday: "long",
    day: "2-digit",
    month: "2-digit",
  });
  return isSameDay(d, new Date()) ? `Heute · ${label}` : label;
}

export function formatEventTime(ev: CalendarEvent): string {
  if (ev.allDay) {
    const days = Math.round(
      (new Date(ev.endAt).getTime() - new Date(ev.startAt).getTime()) /
        86_400_000,
    );
    return days > 1 ? `Ganztägig · ${days} Tage` : "Ganztägig";
  }
  const s = new Date(ev.startAt);
  const e = new Date(ev.endAt);
  return isSameDay(s, e)
    ? `${formatTime(s)} – ${formatTime(e)}`
    : `${formatTime(s)} – ${formatShortDate(e)} ${formatTime(e)}`;
}

export function formatRangeTitle(
  start: Date,
  end: Date,
  view: "week" | "month",
): string {
  if (view === "month")
    return start.toLocaleDateString(LOCALE, { month: "long", year: "numeric" });
  const last = addDays(end, -1);
  const s = formatShortDate(start);
  const e = last.toLocaleDateString(LOCALE, {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  });
  return `${s} – ${e}`;
}

/** A timed event that spans a day boundary or lasts a day or longer belongs in the all-day row. */
export function spansWholeDay(ev: CalendarEvent): boolean {
  if (ev.allDay) return true;
  const s = new Date(ev.startAt);
  const e = new Date(ev.endAt);
  return (
    e.getTime() - s.getTime() >= 86_400_000 ||
    !isSameDay(s, new Date(e.getTime() - 1))
  );
}
