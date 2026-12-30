import { useRef, useState } from 'react';
import { Link, useParams, useNavigate } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { Alert } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { fetchMe } from '@/lib/auth';
import { fetchUnitRoster, fetchUnits } from '@/lib/api';
import { useQuery } from '@tanstack/react-query';
import { cn } from '@/lib/utils';
import { getStatusLabel, getStatusStyle } from '@/lib/roster-status';
import {
  ArrowLeft,
  ChevronLeft,
  ChevronRight,
  Loader2,
  Calendar,
  Clock,
  Home,
  Shield,
  Activity,
} from 'lucide-react';

const DAY_NAMES = ['Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa', 'So'];

function getMondayOfWeek(d: Date): Date {
  const copy = new Date(d);
  const day = copy.getDay();
  const diff = day === 0 ? -6 : 1 - day; // Monday = 1, Sunday = 0 -> go back 6
  copy.setDate(copy.getDate() + diff);
  copy.setHours(0, 0, 0, 0);
  return copy;
}

function getWeekDates(monday: Date): Date[] {
  const dates: Date[] = [];
  for (let i = 0; i < 7; i++) {
    const d = new Date(monday);
    d.setDate(monday.getDate() + i);
    dates.push(d);
  }
  return dates;
}

function formatDayHeader(d: Date): string {
  return d.toLocaleDateString('fr-LU', { day: '2-digit', month: '2-digit' });
}

function isSameDay(a: Date, b: Date): boolean {
  return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
}

/** True if day is in the past or within the next 7 days (today through today+6); false if more than 7 days ahead */
function isDayChoosable(d: Date): boolean {
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  const dayStart = new Date(d);
  dayStart.setHours(0, 0, 0, 0);
  const sixDaysLater = new Date(today);
  sixDaysLater.setDate(today.getDate() + 6);
  sixDaysLater.setHours(23, 59, 59, 999);
  return dayStart <= sixDaysLater;
}

function shiftInWeek(shiftStart: string, weekStart: Date, weekEnd: Date): boolean {
  const d = new Date(shiftStart);
  return d >= weekStart && d <= weekEnd;
}

/** Format "First Last" to "LAST Fi." - first word = given name, rest = full surname */
function abbreviateName(displayName: string): string {
  const parts = displayName.trim().split(/\s+/);
  if (parts.length === 0) return '';
  if (parts.length === 1) return parts[0].toUpperCase();
  const firstInitial = parts[0].charAt(0).toUpperCase();
  const surname = parts.slice(1).join(' ').toUpperCase();
  return `${surname} ${firstInitial}.`;
}

function formatDateShort(iso: string): string {
  return new Date(iso).toLocaleDateString('fr-LU', {
    day: '2-digit',
    month: '2-digit',
    year: '2-digit',
  });
}

function formatTimeRange(start: string, end: string): string {
  const s = new Date(start).toLocaleTimeString('fr-LU', {
    hour: '2-digit',
    minute: '2-digit',
  });
  const e = new Date(end).toLocaleTimeString('fr-LU', {
    hour: '2-digit',
    minute: '2-digit',
  });
  return `${s} - ${e}`;
}

function isCurrentShift(shift: { startAt: string; endAt: string }): boolean {
  const now = new Date();
  const start = new Date(shift.startAt);
  const end = new Date(shift.endAt);
  return now >= start && now <= end;
}

function AssignmentCell({
  assignment,
  currentUserHandle,
}: {
  assignment: {
    userDisplayName: string;
    userHandle: string | null;
    asProfessional: boolean | null;
    isBarracked: boolean | null;
  };
  currentUserHandle: string | null;
}) {
  const isCurrentUser =
    currentUserHandle && assignment.userHandle?.toUpperCase() === currentUserHandle.toUpperCase();
  const abbrev = abbreviateName(assignment.userDisplayName);
  if (!abbrev) return null;

  return (
    <span
      className={cn(
        'inline-flex items-center gap-1.5 text-sm',
        isCurrentUser
          ? 'font-bold text-primary bg-primary/15 rounded px-1.5 py-0.5 -mx-0.5'
          : 'text-foreground'
      )}
    >
      {assignment.isBarracked && !assignment.asProfessional && (
        <Home className="h-3.5 w-3.5 shrink-0 text-muted-foreground" aria-label="In Wache" />
      )}
      {assignment.asProfessional && (
        <Shield className="h-3.5 w-3.5 shrink-0 text-muted-foreground" aria-label="Beruflich" />
      )}
      {abbrev}
    </span>
  );
}

export function RosterDetailPage() {
  const params = useParams({ strict: false, shouldThrow: false });
  const navigate = useNavigate();
  const unitId = params?.unitId ?? '';
  // null = not chosen by the user yet: follow the running shift (or today if none).
  const [chosenWeekStart, setWeekStart] = useState<Date | null>(null);
  const [chosenDay, setSelectedDay] = useState<Date | null>(null);
  const scrolledToCurrentFor = useRef<string | null>(null);

  const { data: user } = useQuery({ queryKey: ['me'], queryFn: fetchMe });
  const { data: roster, isLoading, error } = useQuery({
    queryKey: ['roster', unitId],
    queryFn: () => fetchUnitRoster(unitId),
    enabled: !!unitId,
  });

  // A night shift that started yesterday is grouped under yesterday, so open on its start day.
  const currentShift = roster?.shifts.find(isCurrentShift);
  const defaultDay = currentShift ? new Date(currentShift.startAt) : new Date();
  const selectedDay = chosenDay ?? defaultDay;
  const weekStart = chosenWeekStart ?? getMondayOfWeek(defaultDay);

  // Scroll the running shift into view once per roster; only the visible layout (desktop table
  // or mobile cards) has an offsetParent.
  const currentShiftRef = (el: HTMLElement | null) => {
    if (!el || !el.offsetParent || scrolledToCurrentFor.current === unitId) return;
    scrolledToCurrentFor.current = unitId;
    el.scrollIntoView({ block: 'center', behavior: 'smooth' });
  };
  const { data: unitsRaw } = useQuery({
    queryKey: ['units'],
    queryFn: fetchUnits,
  });

  // Units from the same entity as the current roster (for the unit switcher)
  const entityUnits =
    roster?.unit.entityName && unitsRaw
      ? unitsRaw
          .filter((u) => u.entityName === roster.unit.entityName)
          .sort((a, b) => a.name.localeCompare(b.name))
      : [];

  // Week range for filtering (Monday 00:00 – Sunday 23:59)
  const weekEnd = new Date(weekStart);
  weekEnd.setDate(weekStart.getDate() + 6);
  weekEnd.setHours(23, 59, 59, 999);

  const shiftsInWeek =
    roster?.shifts.filter((s) => shiftInWeek(s.startAt, weekStart, weekEnd)) ?? [];

  // Collect unique position names (ordered) for column headers
  const positionColumns =
    shiftsInWeek.flatMap((s) => s.assignments.map((a) => a.positionName)) ?? [];
  const uniquePositions = [...new Set(positionColumns)];

  // Group shifts by date for row grouping
  const shiftsByDate = shiftsInWeek.reduce(
    (acc, shift) => {
      const dateKey = formatDateShort(shift.startAt);
      if (!acc[dateKey]) acc[dateKey] = [];
      acc[dateKey].push(shift);
      return acc;
    },
    {} as Record<string, typeof shiftsInWeek>
  ) ?? {};

  const allDateGroups = Object.entries(shiftsByDate);
  const selectedDayKey = formatDateShort(
    new Date(selectedDay.getFullYear(), selectedDay.getMonth(), selectedDay.getDate(), 12, 0, 0).toISOString()
  );
  const dateGroups = allDateGroups.filter(([dateKey]) => dateKey === selectedDayKey);

  const goToPrevWeek = () => {
    const prev = new Date(weekStart);
    prev.setDate(prev.getDate() - 7);
    setWeekStart(prev);
    const today = new Date();
    const weekDates = getWeekDates(prev);
    const todayInWeek = weekDates.some((d) => isSameDay(d, today));
    setSelectedDay(todayInWeek ? today : weekDates[0]);
  };

  const goToNextWeek = () => {
    const next = new Date(weekStart);
    next.setDate(next.getDate() + 7);
    setWeekStart(next);
    const today = new Date();
    const weekDates = getWeekDates(next);
    const todayInWeek = weekDates.some((d) => isSameDay(d, today));
    setSelectedDay(todayInWeek ? today : weekDates[0]);
  };

  return (
    <AppLayout>
      <div className="space-y-4">
        <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
          <Link
            to="/rosters"
            className="inline-flex items-center gap-2 text-sm text-muted-foreground hover:text-foreground"
          >
            <ArrowLeft className="h-4 w-4" />
            Zurück zu Dienstplänen
          </Link>
          {roster && entityUnits.length > 0 && (
            <select
              className="w-full max-w-xs rounded-xl border border-input bg-background px-3 py-2 text-sm text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
              value={unitId}
              onChange={(e) => {
                const id = e.target.value;
                if (id) navigate({ to: '/rosters/$unitId', params: { unitId: id } });
              }}
            >
              {entityUnits.map((u) => (
                <option key={u.id} value={u.id}>
                  {u.name}
                </option>
              ))}
            </select>
          )}
        </div>

        {roster && <PageHeader title={roster.unit.name} />}

        {isLoading && (
          <div className="flex items-center justify-center py-16">
            <Loader2 className="h-8 w-8 animate-spin text-muted-foreground" />
          </div>
        )}

        {error && (
          <Alert variant="destructive">
            {error instanceof Error ? error.message : 'Dienstplan konnte nicht geladen werden'}
          </Alert>
        )}

        {roster && roster.shifts.length === 0 && (
          <div className="rounded-lg border border-dashed border-border bg-muted/30 px-6 py-12 text-center">
            <Calendar className="mx-auto h-12 w-12 text-muted-foreground" />
            <h3 className="mt-4 text-sm font-medium text-foreground">
              Keine Schichten für dieses Fahrzeug
            </h3>
            <p className="mt-2 text-sm text-muted-foreground">
              Schichten erscheinen hier nach dem Import aus CIS-Exporten.
            </p>
          </div>
        )}

        {roster && roster.shifts.length > 0 && (
          <>
            {/* Week navigator */}
            <div className="flex flex-col gap-3">
              <div className="flex items-center justify-center gap-2">
                <button
                  type="button"
                  onClick={goToPrevWeek}
                  className="rounded p-2 text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  aria-label="Vorherige Woche"
                >
                  <ChevronLeft className="h-5 w-5" />
                </button>
                <span className="min-w-[220px] text-center text-sm font-medium text-foreground">
                  Von {formatDayHeader(weekStart)} bis{' '}
                  {formatDayHeader(getWeekDates(weekStart)[6])}
                </span>
                <button
                  type="button"
                  onClick={goToNextWeek}
                  className="rounded p-2 text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  aria-label="Nächste Woche"
                >
                  <ChevronRight className="h-5 w-5" />
                </button>
              </div>

              {/* Day headers */}
              <div className="grid grid-cols-7 gap-1 text-center text-sm">
                {getWeekDates(weekStart).map((d) => {
                  const today = new Date();
                  const isToday = isSameDay(d, today);
                  const isSelected = isSameDay(d, selectedDay);
                  const choosable = isDayChoosable(d);
                  return (
                    <button
                      key={d.toISOString()}
                      type="button"
                      disabled={!choosable}
                      onClick={() => choosable && setSelectedDay(new Date(d))}
                      className={cn(
                        'rounded-lg py-2 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
                        !choosable && 'cursor-not-allowed opacity-50',
                        choosable && (isSelected
                          ? 'bg-primary font-semibold text-primary-foreground'
                          : isToday
                            ? 'bg-primary/15 font-semibold text-primary'
                            : 'text-muted-foreground hover:bg-muted hover:text-foreground')
                      )}
                    >
                      <div>{DAY_NAMES[d.getDay() === 0 ? 6 : d.getDay() - 1]}</div>
                      <div className={cn('text-xs', isSelected ? 'text-primary-foreground' : isToday ? 'text-primary' : 'text-muted-foreground')}>
                        {formatDayHeader(d)}
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            {allDateGroups.length === 0 ? (
              <div className="rounded-lg border border-dashed border-border bg-muted/30 px-6 py-12 text-center">
                <Calendar className="mx-auto h-12 w-12 text-muted-foreground" />
                <h3 className="mt-4 text-sm font-medium text-foreground">
                  Keine Schichten in dieser Woche
                </h3>
                <p className="mt-2 text-sm text-muted-foreground">
                  Mit den Pfeilen zu einer anderen Woche wechseln.
                </p>
              </div>
            ) : dateGroups.length === 0 ? (
              <div className="rounded-lg border border-dashed border-border bg-muted/30 px-6 py-12 text-center">
                <Calendar className="mx-auto h-12 w-12 text-muted-foreground" />
                <h3 className="mt-4 text-sm font-medium text-foreground">
                  Keine Schichten am {selectedDayKey}
                </h3>
                <p className="mt-2 text-sm text-muted-foreground">
                  Wähle einen anderen Tag oder wechsle die Woche.
                </p>
              </div>
            ) : (
              <>
            {/* Desktop: one table per day */}
            <div className="hidden space-y-6 md:block">
              {dateGroups.map(([dateKey, shifts]) => (
                <div key={dateKey}>
                  <h2 className="mb-3 text-base font-medium text-foreground">
                    {dateKey}
                  </h2>
                  <div className="overflow-x-auto rounded-lg border border-border">
                    <table className="w-full min-w-0 table-fixed text-sm">
                      <thead>
                        <tr className="border-b border-border bg-muted/50">
                          <th className="w-28 px-4 py-3 text-left font-medium text-foreground">
                            <Clock className="inline h-4 w-4 align-text-bottom" />
                          </th>
                          {uniquePositions.map((pos) => (
                            <th
                              key={pos}
                              className="px-4 py-3 text-left font-medium text-foreground"
                            >
                              {pos}
                            </th>
                          ))}
                        </tr>
                      </thead>
                      <tbody>
                        {shifts.map((shift, i) => {
                          const current = isCurrentShift(shift);
                          return (
                          <tr
                            key={shift.id}
                            ref={current ? currentShiftRef : undefined}
                            className={cn(
                              'border-b border-border last:border-0',
                              current
                                ? 'border-l-4 border-l-primary bg-primary/10'
                                : i % 2 === 0
                                  ? 'bg-background'
                                  : 'bg-muted/20'
                            )}
                          >
                            <td className="w-28 px-4 py-3 text-muted-foreground align-middle">
                              <div className="flex flex-col gap-1">
                                <span className="whitespace-nowrap">
                                  {formatTimeRange(shift.startAt, shift.endAt)}
                                </span>
                                <Badge variant="outline" className={cn('inline-flex w-fit items-center gap-1 border-transparent', getStatusStyle(shift.status).badgeClass)}>
                                  <Activity className="h-3 w-3" />
                                  {getStatusLabel(shift.status)}
                                </Badge>
                                {current && (
                                  <span className="inline-flex w-fit rounded-full bg-primary px-2 py-0.5 text-xs font-semibold text-primary-foreground">
                                    Laufend
                                  </span>
                                )}
                              </div>
                            </td>
                            {uniquePositions.map((pos) => {
                              const a = shift.assignments.find(
                                (x) => x.positionName === pos
                              );
                              return (
                                <td key={pos} className="px-4 py-3 align-middle">
                                  {a ? (
                                    <AssignmentCell
                                      assignment={a}
                                      currentUserHandle={user?.handle ?? null}
                                    />
                                  ) : null}
                                </td>
                              );
                            })}
                          </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  </div>
                </div>
              ))}
            </div>

            {/* Mobile: card layout */}
            <div className="space-y-4 md:hidden">
              {dateGroups.map(([dateKey, shifts]) => (
                <div key={dateKey}>
                  <h3 className="mb-2 text-sm font-medium text-muted-foreground">
                    {dateKey}
                  </h3>
                  <div className="space-y-2">
                    {shifts.map((shift) => {
                      const current = isCurrentShift(shift);
                      return (
                      <div
                        key={shift.id}
                        ref={current ? currentShiftRef : undefined}
                        className={cn(
                          'rounded-lg border p-4',
                          current
                            ? 'border-2 border-primary bg-primary/10'
                            : 'border border-border bg-card'
                        )}
                      >
                        <div className="mb-3 flex flex-col gap-1">
                          <span className="font-medium text-foreground">
                            {formatTimeRange(shift.startAt, shift.endAt)}
                          </span>
                          <Badge variant="outline" className={cn('inline-flex w-fit items-center gap-1 border-transparent', getStatusStyle(shift.status).badgeClass)}>
                            <Activity className="h-3 w-3" />
                            {getStatusLabel(shift.status)}
                          </Badge>
                          {current && (
                            <span className="inline-flex w-fit rounded-full bg-primary px-2 py-0.5 text-xs font-semibold text-primary-foreground">
                              Laufend
                            </span>
                          )}
                        </div>
                        <div className="space-y-2">
                          {shift.assignments.map((a) => (
                            <div
                              key={a.positionName}
                              className="flex items-center justify-between gap-2 text-sm"
                            >
                              <span className="text-muted-foreground">
                                {a.positionName}
                              </span>
                              <AssignmentCell
                                assignment={a}
                                currentUserHandle={user?.handle ?? null}
                              />
                            </div>
                          ))}
                        </div>
                      </div>
                      );
                    })}
                  </div>
                </div>
              ))}
            </div>
              </>
            )}
          </>
        )}
      </div>
    </AppLayout>
  );
}
