import { EventChip } from "@/components/calendar/EventItems";
import type { CalendarEvent, CalendarListItem } from "@/lib/calendars-api";
import { formatDayHeading, formatEventTime } from "@/lib/calendar-dates";
import { CalendarDays, MapPin } from "lucide-react";

/** Stacked per-day list — the mobile layout of the week view. */
export function DayList({
  days,
  eventsByDay,
  calendarById,
  onEventClick,
}: {
  days: Date[];
  eventsByDay: CalendarEvent[][];
  calendarById: Map<string, CalendarListItem>;
  onEventClick: (ev: CalendarEvent) => void;
}) {
  const total = eventsByDay.reduce((n, list) => n + list.length, 0);
  if (total === 0) {
    return (
      <div className="py-16 text-center text-muted-foreground">
        <CalendarDays className="mx-auto mb-2 h-8 w-8 opacity-40" />
        <p className="text-sm">Keine Termine in dieser Woche.</p>
      </div>
    );
  }
  return (
    <div className="divide-y divide-border">
      {days.map((day, i) => {
        const events = eventsByDay[i];
        if (events.length === 0) return null;
        return (
          <section key={day.getTime()} className="px-4 py-3">
            <h3 className="mb-2 text-xs font-medium capitalize text-muted-foreground">
              {formatDayHeading(day)}
            </h3>
            <ul className="space-y-1.5">
              {events.map((ev) => {
                const cal = calendarById.get(ev.calendarId);
                return (
                  <li key={ev.id}>
                    <EventChip
                      event={ev}
                      calendar={cal}
                      onClick={() => onEventClick(ev)}
                      showTime={false}
                      className="py-2 text-sm"
                    />
                    <p className="mt-0.5 flex flex-wrap items-center gap-x-2 pl-2 text-xs tabular-nums text-muted-foreground">
                      <span>{formatEventTime(ev)}</span>
                      {ev.location ? (
                        <span className="flex items-center gap-1">
                          <MapPin className="h-3 w-3" /> {ev.location}
                        </span>
                      ) : null}
                      {cal ? <span>{cal.name}</span> : null}
                    </p>
                  </li>
                );
              })}
            </ul>
          </section>
        );
      })}
    </div>
  );
}
