import type { CSSProperties } from "react";
import { KioskCalendarIcon } from "@/components/KioskCalendarIcon";
import type { CalendarEvent, CalendarListItem } from "@/lib/calendars-api";
import { formatTime } from "@/lib/calendar-dates";
import { normalizeKioskCalendarColor } from "@/lib/kiosk-calendar-appearance";
import { cn } from "@/lib/utils";
import { Repeat } from "lucide-react";

function calendarColor(cal: CalendarListItem | undefined): string {
  return normalizeKioskCalendarColor(cal?.color);
}

/** Compact one-line chip for month cells and the all-day row. */
export function EventChip({
  event,
  calendar,
  onClick,
  className,
  style,
  showTime = true,
}: {
  event: CalendarEvent;
  calendar: CalendarListItem | undefined;
  onClick: () => void;
  className?: string;
  style?: CSSProperties;
  showTime?: boolean;
}) {
  const color = calendarColor(calendar);
  const readOnly = !(calendar?.canWrite ?? false);
  return (
    <button
      type="button"
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      title={`${event.summary}${calendar ? ` · ${calendar.name}` : ""}`}
      className={cn(
        "flex w-full min-w-0 items-center gap-1 rounded px-1.5 py-0.5 text-left text-xs leading-tight",
        "hover:brightness-95 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
        readOnly ? "cursor-default" : "cursor-pointer",
        className,
      )}
      style={{
        backgroundColor: `${color}26`,
        borderLeft: `3px solid ${color}`,
        ...style,
      }}
    >
      {calendar ? (
        <KioskCalendarIcon
          icon={calendar.icon}
          className="h-3 w-3 shrink-0"
          style={{ color }}
        />
      ) : null}
      {showTime && !event.allDay ? (
        <span className="shrink-0 tabular-nums text-muted-foreground">
          {formatTime(new Date(event.startAt))}
        </span>
      ) : null}
      <span className="min-w-0 flex-1 truncate font-medium">
        {event.summary}
      </span>
      {event.isRecurring ? (
        <Repeat
          className="h-3 w-3 shrink-0 opacity-60"
          aria-label="Wiederholt sich"
        />
      ) : null}
    </button>
  );
}

/** Absolutely positioned block inside a week-view day column. */
export function EventBlock({
  event,
  calendar,
  onClick,
  top,
  height,
  left,
  width,
  startLabel,
  endLabel,
}: {
  event: CalendarEvent;
  calendar: CalendarListItem | undefined;
  onClick: () => void;
  top: string;
  height: string;
  left: string;
  width: string;
  startLabel: string;
  endLabel: string;
}) {
  const color = calendarColor(calendar);
  const readOnly = !(calendar?.canWrite ?? false);
  return (
    <button
      type="button"
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      title={`${startLabel} – ${endLabel} · ${event.summary}${calendar ? ` · ${calendar.name}` : ""}`}
      className={cn(
        "absolute overflow-hidden rounded-md border border-background/60 px-1.5 py-1 text-left text-xs leading-tight shadow-sm",
        "hover:z-20 hover:brightness-95 focus-visible:z-20 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
        readOnly ? "cursor-default" : "cursor-pointer",
      )}
      style={{
        top,
        height,
        left,
        width,
        backgroundColor: `${color}2e`,
        borderLeft: `3px solid ${color}`,
      }}
    >
      <div className="flex items-center gap-1">
        {calendar ? (
          <KioskCalendarIcon
            icon={calendar.icon}
            className="h-3 w-3 shrink-0"
            style={{ color }}
          />
        ) : null}
        <span className="min-w-0 flex-1 truncate font-medium">
          {event.summary}
        </span>
        {event.isRecurring ? (
          <Repeat
            className="h-3 w-3 shrink-0 opacity-60"
            aria-label="Wiederholt sich"
          />
        ) : null}
      </div>
      <div className="truncate tabular-nums text-muted-foreground">
        {startLabel} – {endLabel}
      </div>
      {event.location ? (
        <div className="truncate text-muted-foreground">{event.location}</div>
      ) : null}
    </button>
  );
}
