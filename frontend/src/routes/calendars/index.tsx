import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { AppLayout } from "@/components/AppLayout";
import { CalendarSidebar } from "@/components/calendar/CalendarSidebar";
import { CalendarToolbar } from "@/components/calendar/CalendarToolbar";
import {
  EventDialog,
  type EventDefaults,
} from "@/components/calendar/EventDialog";
import { MonthView } from "@/components/calendar/MonthView";
import { WeekView } from "@/components/calendar/WeekView";
import { PageHeader } from "@/components/PageHeader";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { fetchMe } from "@/lib/auth";
import {
  calendarKeys,
  fetchCalendarEvents,
  type CalendarEvent,
  type EventWindow,
} from "@/lib/calendars-api";
import {
  addDays,
  addMonths,
  type CalendarView,
  type CalendarsSearch,
  formatRangeTitle,
  monthGridDays,
  parseDateKey,
  startOfDay,
  startOfWeek,
  toDateKey,
} from "@/lib/calendar-dates";
import { CALENDARS_MANAGE_PERMISSION } from "@/lib/route-guards";
import { canManageActivities } from "@/lib/activity-permissions";
import { Loader2, Plus } from "lucide-react";

export function CalendarsPage() {
  const search: CalendarsSearch = useSearch({ from: "/calendars" });
  const navigate = useNavigate();
  const view: CalendarView = search.view === "month" ? "month" : "week";
  const anchor = useMemo(
    () =>
      (search.date ? parseDateKey(search.date) : null) ??
      startOfDay(new Date()),
    [search.date],
  );

  const [hidden, setHidden] = useState<Set<string>>(() => new Set());
  const [dialogOpen, setDialogOpen] = useState(false);
  const [dialogKey, setDialogKey] = useState(0);
  const [editing, setEditing] = useState<CalendarEvent | null>(null);
  const [defaults, setDefaults] = useState<EventDefaults>(() =>
    defaultSlot(startOfDay(new Date())),
  );

  const weekStart = useMemo(() => startOfWeek(anchor), [anchor]);
  const monthDays = useMemo(() => monthGridDays(anchor), [anchor]);
  const { start, end } = useMemo(() => {
    if (view === "week")
      return { start: weekStart, end: addDays(weekStart, 7) };
    return {
      start: monthDays[0],
      end: addDays(monthDays[0], monthDays.length),
    };
  }, [view, weekStart, monthDays]);
  const window_: EventWindow = useMemo(
    () => ({ from: start.toISOString(), to: end.toISOString() }),
    [start, end],
  );

  const { data: me } = useQuery({
    queryKey: ["me"],
    queryFn: fetchMe,
    staleTime: 60_000,
  });
  const canManage =
    me?.permissions.includes(CALENDARS_MANAGE_PERMISSION) ?? false;
  const canCreateActivity = canManageActivities(me?.permissions);

  const eventsQuery = useQuery({
    queryKey: calendarKeys.events(window_),
    queryFn: () => fetchCalendarEvents(window_),
    staleTime: 30_000,
  });

  const calendars = useMemo(
    () => eventsQuery.data?.calendars ?? [],
    [eventsQuery.data],
  );
  const writableCalendars = useMemo(
    () => calendars.filter((c) => c.canWrite),
    [calendars],
  );
  const calendarById = useMemo(
    () => new Map(calendars.map((c) => [c.id, c])),
    [calendars],
  );
  const visibleEvents = useMemo(
    () =>
      (eventsQuery.data?.events ?? []).filter(
        (ev) => !hidden.has(ev.calendarId),
      ),
    [eventsQuery.data, hidden],
  );
  const canCreate = writableCalendars.length > 0;

  function go(next: { view?: CalendarView; date?: Date }) {
    navigate({
      to: "/calendars",
      search: {
        view: next.view ?? view,
        date: next.date ? toDateKey(next.date) : (search.date ?? ""),
      },
    });
  }

  function shift(direction: -1 | 1) {
    go({
      date:
        view === "week"
          ? addDays(weekStart, 7 * direction)
          : addMonths(anchor, direction),
    });
  }

  function openCreate(slot: EventDefaults) {
    if (!canCreate) return;
    setEditing(null);
    setDefaults(slot);
    setDialogKey((k) => k + 1);
    setDialogOpen(true);
  }

  function openEdit(ev: CalendarEvent) {
    setEditing(ev);
    setDialogKey((k) => k + 1);
    setDialogOpen(true);
  }

  function toggleCalendar(id: string) {
    setHidden((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  const today = startOfDay(new Date());
  const defaultDay = today >= start && today < end ? today : start;

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Kalender"
          action={
            canCreate ? (
              <Button onClick={() => openCreate(defaultSlot(defaultDay))}>
                <Plus className="mr-2 h-4 w-4" />
                Termin erstellen
              </Button>
            ) : undefined
          }
        />

        {dialogOpen ? (
          <EventDialog
            key={dialogKey}
            open={dialogOpen}
            onOpenChange={setDialogOpen}
            event={editing}
            calendars={calendars}
            defaults={defaults}
            onCreateActivity={
              canCreateActivity
                ? (event: CalendarEvent) =>
                    navigate({
                      to: "/activities/new",
                      search: {
                        calendarId: event.calendarId,
                        eventUid: event.uid,
                        occurrenceStart: event.recurrenceId ?? "",
                      },
                    })
                : undefined
            }
          />
        ) : null}

        <div className="grid gap-6 lg:grid-cols-[260px_1fr]">
          <CalendarSidebar
            calendars={calendars}
            hidden={hidden}
            onToggle={toggleCalendar}
            loading={eventsQuery.isLoading}
            canManage={canManage}
          />

          <Card className="overflow-hidden">
            <CardContent className="p-0">
              <CalendarToolbar
                title={formatRangeTitle(
                  view === "week" ? weekStart : anchor,
                  end,
                  view,
                )}
                view={view}
                onViewChange={(v) => go({ view: v })}
                onPrev={() => shift(-1)}
                onNext={() => shift(1)}
                onToday={() => go({ date: today })}
              />

              {eventsQuery.isLoading ? (
                <div className="flex items-center justify-center gap-2 py-16">
                  <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
                  <span className="text-sm text-muted-foreground">
                    Termine werden geladen …
                  </span>
                </div>
              ) : eventsQuery.isError ? (
                <div className="py-16 text-center text-sm text-destructive">
                  {eventsQuery.error instanceof Error
                    ? eventsQuery.error.message
                    : "Termine konnten nicht geladen werden"}
                </div>
              ) : view === "week" ? (
                <WeekView
                  weekStart={weekStart}
                  events={visibleEvents}
                  calendarById={calendarById}
                  canCreate={canCreate}
                  onEventClick={openEdit}
                  onSlotClick={(s, e, allDay) =>
                    openCreate({ start: s, end: e, allDay })
                  }
                />
              ) : (
                <MonthView
                  anchor={anchor}
                  days={monthDays}
                  events={visibleEvents}
                  calendarById={calendarById}
                  canCreate={canCreate}
                  onEventClick={openEdit}
                  onDayClick={(day) => {
                    const s = startOfDay(day);
                    openCreate({ start: s, end: addDays(s, 1), allDay: true });
                  }}
                  onMoreClick={(day) => go({ view: "week", date: day })}
                />
              )}
            </CardContent>
          </Card>
        </div>
      </div>
    </AppLayout>
  );
}

/** 09:00–10:00 on `day` — the default slot for the header button. */
function defaultSlot(day: Date): EventDefaults {
  const start = new Date(day);
  start.setHours(9, 0, 0, 0);
  const end = new Date(start);
  end.setHours(10, 0, 0, 0);
  return { start, end, allDay: false };
}
