import { useEffect, useMemo, useRef, useState, type MouseEvent } from "react";
import { DayList } from "@/components/calendar/DayList";
import { EventBlock, EventChip } from "@/components/calendar/EventItems";
import type { CalendarEvent, CalendarListItem } from "@/lib/calendars-api";
import {
  MINUTES_PER_DAY,
  WEEKDAY_SHORT,
  formatTime,
  isSameDay,
  minutesOfDay,
  pad,
  weekDays,
} from "@/lib/calendar-dates";
import {
  dayLists,
  layoutColumns,
  splitWeekEvents,
} from "@/lib/calendar-layout";
import { cn } from "@/lib/utils";

const HOUR_PX = 48;
const GRID_HEIGHT = 24 * HOUR_PX;
const SCROLL_TO_HOUR = 7;
const SLOT_MINUTES = 30;
const GUTTER = "56px";

function useNowMinutes(): number {
  const [now, setNow] = useState(() => minutesOfDay(new Date()));
  useEffect(() => {
    const id = window.setInterval(
      () => setNow(minutesOfDay(new Date())),
      60_000,
    );
    return () => window.clearInterval(id);
  }, []);
  return now;
}

/** Seven-column time grid (desktop) with a stacked per-day list below `md`. */
export function WeekView({
  weekStart,
  events,
  calendarById,
  canCreate,
  onEventClick,
  onSlotClick,
}: {
  weekStart: Date;
  events: CalendarEvent[];
  calendarById: Map<string, CalendarListItem>;
  canCreate: boolean;
  /** Click on an event (read-only calendars open a read-only dialog). */
  onEventClick: (ev: CalendarEvent) => void;
  /** Click on an empty slot or all-day cell. */
  onSlotClick: (start: Date, end: Date, allDay: boolean) => void;
}) {
  const days = useMemo(() => weekDays(weekStart), [weekStart]);
  const { timed, allDay } = useMemo(
    () => splitWeekEvents(events, weekStart),
    [events, weekStart],
  );
  const columns = useMemo(
    () =>
      days.map((_, i) => layoutColumns(timed.filter((s) => s.dayIndex === i))),
    [days, timed],
  );
  const eventsByDay = useMemo(() => dayLists(events, days), [events, days]);
  const laneCount = allDay.reduce((max, s) => Math.max(max, s.lane + 1), 0);
  const nowMin = useNowMinutes();
  const today = new Date();
  const todayIndex = days.findIndex((d) => isSameDay(d, today));

  const scrollRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = scrollRef.current;
    if (el) el.scrollTop = SCROLL_TO_HOUR * HOUR_PX - 8;
  }, [weekStart]);

  function handleColumnClick(dayIndex: number, e: MouseEvent<HTMLDivElement>) {
    if (!canCreate) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const minutes = ((e.clientY - rect.top) / rect.height) * MINUTES_PER_DAY;
    const startMin = Math.max(
      0,
      Math.min(
        MINUTES_PER_DAY - SLOT_MINUTES,
        Math.floor(minutes / SLOT_MINUTES) * SLOT_MINUTES,
      ),
    );
    const start = new Date(days[dayIndex]);
    start.setHours(0, startMin, 0, 0);
    const end = new Date(start.getTime() + 60 * 60_000);
    onSlotClick(start, end, false);
  }

  function handleAllDayClick(dayIndex: number) {
    if (!canCreate) return;
    const start = new Date(days[dayIndex]);
    start.setHours(0, 0, 0, 0);
    const end = new Date(start);
    end.setDate(end.getDate() + 1);
    onSlotClick(start, end, true);
  }

  const gridCols = {
    gridTemplateColumns: `${GUTTER} repeat(7, minmax(0, 1fr))`,
  };

  return (
    <>
      {/* Mobile: stacked days */}
      <div className="md:hidden">
        <div className="grid grid-cols-7 gap-1 border-b border-border px-2 py-2 text-center text-xs">
          {days.map((d, i) => (
            <div
              key={d.getTime()}
              className={cn(
                "rounded-md py-1",
                i === todayIndex
                  ? "bg-primary/15 font-semibold text-primary"
                  : "text-muted-foreground",
              )}
            >
              <div>{WEEKDAY_SHORT[i]}</div>
              <div
                className={cn(
                  "text-[11px]",
                  i === todayIndex ? "text-primary" : "",
                )}
              >
                {pad(d.getDate())}.{pad(d.getMonth() + 1)}.
              </div>
            </div>
          ))}
        </div>
        <DayList
          days={days}
          eventsByDay={eventsByDay}
          calendarById={calendarById}
          onEventClick={onEventClick}
        />
      </div>

      {/* Desktop: time grid */}
      <div className="hidden md:block">
        <div
          className="sticky top-0 z-10 grid border-b border-border bg-card text-center text-sm"
          style={gridCols}
        >
          <div />
          {days.map((d, i) => {
            const isToday = i === todayIndex;
            return (
              <div
                key={d.getTime()}
                className={cn(
                  "border-l border-border py-2",
                  isToday
                    ? "bg-primary/15 font-semibold text-primary"
                    : "text-muted-foreground",
                )}
              >
                <div>{WEEKDAY_SHORT[i]}</div>
                <div
                  className={cn(
                    "text-xs",
                    isToday ? "text-primary" : "text-muted-foreground",
                  )}
                >
                  {pad(d.getDate())}.{pad(d.getMonth() + 1)}.
                </div>
              </div>
            );
          })}
        </div>

        {/* All-day row */}
        <div className="grid border-b border-border" style={gridCols}>
          <div className="px-1 py-1 text-right text-[10px] uppercase tracking-wide text-muted-foreground">
            Ganztägig
          </div>
          <div
            className="relative col-span-7 grid"
            style={{ gridTemplateColumns: "repeat(7, minmax(0, 1fr))" }}
          >
            {days.map((d, i) => (
              <div
                key={d.getTime()}
                role={canCreate ? "button" : undefined}
                tabIndex={canCreate ? 0 : undefined}
                aria-label={
                  canCreate
                    ? `Ganztägigen Termin am ${pad(d.getDate())}.${pad(d.getMonth() + 1)}. anlegen`
                    : undefined
                }
                onClick={() => handleAllDayClick(i)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    handleAllDayClick(i);
                  }
                }}
                className={cn(
                  "border-l border-border",
                  i === todayIndex && "bg-primary/5",
                  canCreate && "cursor-pointer hover:bg-muted/40",
                )}
                style={{
                  gridColumn: i + 1,
                  gridRow: `1 / span ${Math.max(1, laneCount)}`,
                  minHeight: 28,
                }}
              />
            ))}
            {allDay.map((s) => (
              <div
                key={`${s.event.id}-${s.fromDay}`}
                className="px-0.5 py-0.5"
                style={{
                  gridColumn: `${s.fromDay + 1} / ${s.toDay + 2}`,
                  gridRow: s.lane + 1,
                }}
              >
                <EventChip
                  event={s.event}
                  calendar={calendarById.get(s.event.calendarId)}
                  onClick={() => onEventClick(s.event)}
                  showTime={false}
                />
              </div>
            ))}
          </div>
        </div>

        {/* Hours */}
        <div ref={scrollRef} className="max-h-[65vh] overflow-y-auto">
          <div
            className="relative grid"
            style={{ ...gridCols, height: GRID_HEIGHT }}
          >
            {/* Gutter labels */}
            <div className="relative">
              {Array.from({ length: 24 }, (_, h) => (
                <div
                  key={h}
                  className="absolute right-1 -translate-y-1/2 text-[11px] tabular-nums text-muted-foreground"
                  style={{ top: h * HOUR_PX }}
                >
                  {h === 0 ? "" : `${pad(h)}:00`}
                </div>
              ))}
            </div>
            {days.map((d, i) => {
              const isToday = i === todayIndex;
              return (
                <div
                  key={d.getTime()}
                  className={cn(
                    "relative border-l border-border",
                    isToday && "bg-primary/5",
                    canCreate && "cursor-pointer",
                  )}
                  onClick={(e) => handleColumnClick(i, e)}
                  role={canCreate ? "button" : undefined}
                  aria-label={
                    canCreate
                      ? `Termin am ${pad(d.getDate())}.${pad(d.getMonth() + 1)}. anlegen`
                      : undefined
                  }
                >
                  {Array.from({ length: 24 }, (_, h) => (
                    <div
                      key={h}
                      className={cn(
                        "absolute inset-x-0 border-t",
                        h % 1 === 0 ? "border-border/70" : "border-border/30",
                      )}
                      style={{ top: h * HOUR_PX }}
                    />
                  ))}
                  {columns[i].map((seg) => {
                    const gap = 2;
                    const widthPct = 100 / seg.cols;
                    const start = new Date(seg.event.startAt);
                    const end = new Date(seg.event.endAt);
                    return (
                      <EventBlock
                        key={seg.event.id}
                        event={seg.event}
                        calendar={calendarById.get(seg.event.calendarId)}
                        onClick={() => onEventClick(seg.event)}
                        top={`${(seg.startMin / MINUTES_PER_DAY) * 100}%`}
                        height={`calc(${((seg.endMin - seg.startMin) / MINUTES_PER_DAY) * 100}% - ${gap}px)`}
                        left={`calc(${seg.col * widthPct}% + ${gap}px)`}
                        width={`calc(${widthPct}% - ${gap * 2}px)`}
                        startLabel={formatTime(start)}
                        endLabel={formatTime(end)}
                      />
                    );
                  })}
                  {isToday ? (
                    <div
                      className="pointer-events-none absolute inset-x-0 z-10 border-t-2 border-red-500"
                      style={{ top: (nowMin / MINUTES_PER_DAY) * 100 + "%" }}
                      aria-hidden
                    >
                      <span className="absolute -left-1 -top-[5px] h-2 w-2 rounded-full bg-red-500" />
                    </div>
                  ) : null}
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </>
  );
}
