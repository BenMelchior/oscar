import { useMemo } from "react";
import { EventChip } from "@/components/calendar/EventItems";
import type { CalendarEvent, CalendarListItem } from "@/lib/calendars-api";
import { WEEKDAY_SHORT, isSameDay } from "@/lib/calendar-dates";
import { monthCells } from "@/lib/calendar-layout";
import { cn } from "@/lib/utils";

const MAX_CHIPS = 3;

/** Six-by-seven month grid with up to three chips per day and a "+n weitere" link. */
export function MonthView({
  anchor,
  days,
  events,
  calendarById,
  canCreate,
  onEventClick,
  onDayClick,
  onMoreClick,
}: {
  anchor: Date;
  days: Date[];
  events: CalendarEvent[];
  calendarById: Map<string, CalendarListItem>;
  canCreate: boolean;
  onEventClick: (ev: CalendarEvent) => void;
  /** Click on the empty part of a cell: create an all-day event that day. */
  onDayClick: (day: Date) => void;
  /** Click on "+n weitere": switch to the week of that day. */
  onMoreClick: (day: Date) => void;
}) {
  const cells = useMemo(() => monthCells(events, days), [events, days]);
  const today = new Date();

  return (
    <div>
      <div className="grid grid-cols-7 border-b border-border text-center text-xs font-medium text-muted-foreground">
        {WEEKDAY_SHORT.map((d) => (
          <div key={d} className="py-2">
            {d}
          </div>
        ))}
      </div>
      <div className="grid grid-cols-7">
        {days.map((day, i) => {
          const inMonth = day.getMonth() === anchor.getMonth();
          const isToday = isSameDay(day, today);
          const dayEvents = cells[i];
          const shown = dayEvents.slice(0, MAX_CHIPS);
          const more = dayEvents.length - shown.length;
          return (
            <div
              key={day.getTime()}
              role={canCreate ? "button" : undefined}
              tabIndex={canCreate ? 0 : undefined}
              aria-label={
                canCreate
                  ? `Termin am ${day.toLocaleDateString("de-LU")} anlegen`
                  : undefined
              }
              onClick={() => canCreate && onDayClick(day)}
              onKeyDown={(e) => {
                if (canCreate && (e.key === "Enter" || e.key === " ")) {
                  e.preventDefault();
                  onDayClick(day);
                }
              }}
              className={cn(
                "flex min-h-[6.5rem] flex-col gap-0.5 border-b border-r border-border p-1 text-left",
                i % 7 === 0 && "border-l",
                !inMonth && "bg-muted/30 text-muted-foreground",
                isToday && "bg-primary/5",
                canCreate && "cursor-pointer hover:bg-muted/40",
              )}
            >
              <div className="flex items-center justify-between px-0.5">
                <span
                  className={cn(
                    "inline-flex h-6 w-6 items-center justify-center rounded-full text-xs",
                    isToday
                      ? "bg-primary font-semibold text-primary-foreground"
                      : inMonth
                        ? "font-medium"
                        : "",
                  )}
                >
                  {day.getDate()}
                </span>
              </div>
              {shown.map((ev) => (
                <EventChip
                  key={`${ev.id}-${i}`}
                  event={ev}
                  calendar={calendarById.get(ev.calendarId)}
                  onClick={() => onEventClick(ev)}
                />
              ))}
              {more > 0 ? (
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onMoreClick(day);
                  }}
                  className="px-1 text-left text-xs text-muted-foreground underline-offset-2 hover:underline"
                >
                  +{more} weitere
                </button>
              ) : null}
            </div>
          );
        })}
      </div>
    </div>
  );
}
