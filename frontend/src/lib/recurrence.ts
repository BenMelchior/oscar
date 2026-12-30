import type {
  RecurrenceFreq,
  RecurrenceRule,
  RecurrenceWeekday,
} from "@/lib/calendars-api";

export const WEEKDAYS: ReadonlyArray<{ id: RecurrenceWeekday; label: string }> =
  [
    { id: "mo", label: "Mo" },
    { id: "tu", label: "Di" },
    { id: "we", label: "Mi" },
    { id: "th", label: "Do" },
    { id: "fr", label: "Fr" },
    { id: "sa", label: "Sa" },
    { id: "su", label: "So" },
  ];

export const FREQ_LABELS: Record<RecurrenceFreq, string> = {
  daily: "Täglich",
  weekly: "Wöchentlich",
  monthly: "Monatlich",
  yearly: "Jährlich",
};

/** Weekday id of a local date (Monday-first ids). */
export function weekdayOf(d: Date): RecurrenceWeekday {
  return WEEKDAYS[(d.getDay() + 6) % 7].id;
}

export function defaultRule(freq: RecurrenceFreq, start: Date): RecurrenceRule {
  return {
    freq,
    interval: 1,
    byWeekday: freq === "weekly" ? [weekdayOf(start)] : [],
    until: null,
    count: null,
  };
}

const UNIT_PLURAL: Record<RecurrenceFreq, string> = {
  daily: "Tage",
  weekly: "Wochen",
  monthly: "Monate",
  yearly: "Jahre",
};

/** German one-liner such as "Alle 2 Wochen am Mo, Mi · bis 31.12.2026". */
export function describeRecurrence(rule: RecurrenceRule, start: Date): string {
  let base: string;
  if (rule.interval <= 1) {
    base = FREQ_LABELS[rule.freq];
  } else {
    base = `Alle ${rule.interval} ${UNIT_PLURAL[rule.freq]}`;
  }
  if (rule.freq === "weekly") {
    const days = (
      rule.byWeekday.length > 0 ? rule.byWeekday : [weekdayOf(start)]
    )
      .map((id) => WEEKDAYS.find((w) => w.id === id)?.label ?? id)
      .join(", ");
    base += ` am ${days}`;
  } else if (rule.freq === "monthly") {
    base += ` am ${start.getDate()}.`;
  } else if (rule.freq === "yearly") {
    base += ` am ${start.toLocaleDateString("de-LU", { day: "2-digit", month: "2-digit" })}`;
  }
  if (rule.until) {
    base += ` · bis ${new Date(rule.until).toLocaleDateString("de-LU", { day: "2-digit", month: "2-digit", year: "numeric" })}`;
  } else if (rule.count) {
    base += ` · ${rule.count} ${rule.count === 1 ? "Termin" : "Termine"}`;
  }
  return base;
}
