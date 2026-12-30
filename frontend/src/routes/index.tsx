import { Link } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { Card, CardContent } from '@/components/ui/card';
import { WelcomeHeader } from '@/components/WelcomeHeader';
import { Alert } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { fetchMe } from '@/lib/auth';
import {
  fetchOverviewCalendars,
  fetchUnits,
  fetchMyCurrentShift,
  fetchInterventionStats,
  type UnitItem,
  type RosterAssignment,
} from '@/lib/api';
import { OscarMark } from '@/components/brand/OscarLogo';
import { CalendarEventsColumn } from '@/components/CalendarEventsColumn';
import { InterventionStatsCard } from '@/components/InterventionStatsCard';
import { RecentInterventionsCard } from '@/components/RecentInterventionsCard';
import { OpenResponseRoundsWidget } from '@/components/dashboard/OpenResponseRoundsWidget';
import { OpenSurveysWidget } from '@/components/activities/OpenSurveysWidget';
import { getStatusLabel, getStatusStyle } from '@/lib/roster-status';
import {
  defaultOverviewDashboardWidgets,
  DEFAULT_RECENT_INTERVENTIONS_HOURS,
  type OverviewDashboardWidgetId,
  visibleDashboardWidgets,
} from '@/lib/overview-dashboard';
import { canViewAlarms } from '@/lib/alarm-permissions';
import { useQuery } from '@tanstack/react-query';
import { cn } from '@/lib/utils';
import { Activity, Car, ChevronRight, Clock, Home, Loader2, Shield } from 'lucide-react';

function abbreviateName(displayName: string): string {
  const parts = displayName.trim().split(/\s+/);
  if (parts.length === 0) return '';
  if (parts.length === 1) return parts[0].toUpperCase();
  const firstInitial = parts[0].charAt(0).toUpperCase();
  const surname = parts.slice(1).join(' ').toUpperCase();
  return `${surname} ${firstInitial}.`;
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

function AssignmentChip({
  assignment,
  currentUserHandle,
}: {
  assignment: RosterAssignment;
  currentUserHandle: string | null;
}) {
  const isCurrentUser =
    currentUserHandle &&
    assignment.userHandle?.toUpperCase() === currentUserHandle.toUpperCase();
  const abbrev = abbreviateName(assignment.userDisplayName);
  if (!abbrev) return null;
  return (
    <span
      className={cn(
        'inline-flex items-center gap-1 text-xs',
        isCurrentUser
          ? 'font-bold text-primary bg-primary/15 rounded px-1.5 py-0.5'
          : 'text-muted-foreground'
      )}
    >
      {assignment.isBarracked && !assignment.asProfessional && (
        <Home className="h-3 w-3 shrink-0" aria-label="Caserné" />
      )}
      {assignment.asProfessional && (
        <Shield className="h-3 w-3 shrink-0" aria-label="Professionnel" />
      )}
      {abbrev}
    </span>
  );
}

export function HomePage() {
  const { data: user } = useQuery({ queryKey: ['me'], queryFn: fetchMe });
  const canViewAll = user?.permissions?.includes('rosters:view_all') ?? false;

  const { data: unitsRaw, isLoading, error } = useQuery({
    queryKey: ['units'],
    queryFn: fetchUnits,
  });

  const { data: myCurrentShift, isLoading: shiftLoading } = useQuery({
    queryKey: ['my-current-shift'],
    queryFn: fetchMyCurrentShift,
  });

  const canReadCalendars = user?.permissions?.includes('calendars:read') ?? false;
  const canReadAlarms = canViewAlarms(user?.permissions);

  const {
    data: interventionStats,
    isLoading: statsLoading,
    error: statsError,
  } = useQuery({
    queryKey: ['intervention-stats'],
    queryFn: fetchInterventionStats,
    enabled: !!user && canReadAlarms,
    refetchInterval: 60_000,
  });

  const {
    data: overviewCalendars,
    isLoading: calendarsLoading,
    error: calendarsError,
  } = useQuery({
    queryKey: ['overview-calendars'],
    queryFn: fetchOverviewCalendars,
    enabled: !!user && canReadCalendars,
    refetchInterval: 60_000,
  });

  const calendarFeeds =
    overviewCalendars?.calendars.map((cal) => ({
      name: cal.name,
      color: cal.color,
      icon: cal.icon,
      events: cal.events,
    })) ?? [];
  const hasCalendarEvents = calendarFeeds.some((c) => c.events.length > 0);

  const units =
    unitsRaw && canViewAll && user?.entityNames?.length
      ? unitsRaw.filter(
          (u) => u.entityName && user.entityNames.includes(u.entityName)
        )
      : unitsRaw ?? [];

  const dashboardWidgets = visibleDashboardWidgets(
    user?.overviewDashboardWidgets ?? defaultOverviewDashboardWidgets(),
    { canReadCalendars, canReadAlarms }
  );

  const renderWidget = (id: OverviewDashboardWidgetId) => {
    switch (id) {
      case 'current_shift':
        if (shiftLoading || !myCurrentShift) return null;
        return (
          <section key={id}>
            <h2 className="mb-4 text-lg font-semibold">Aktuelle Schicht</h2>
            <Card className="overflow-hidden">
              <div className="border-b border-border bg-muted/40 px-5 py-4 flex flex-wrap items-center gap-3">
                <Link
                  to="/rosters/$unitId"
                  params={{ unitId: myCurrentShift.unit.id }}
                  className="font-medium text-foreground hover:underline flex items-center gap-2"
                >
                  <Car className="h-4 w-4 shrink-0 text-muted-foreground" />
                  {myCurrentShift.unit.name}
                </Link>
                <span className="inline-flex items-center gap-1.5 text-sm text-muted-foreground">
                  <Clock className="h-4 w-4" />
                  {formatTimeRange(myCurrentShift.shift.startAt, myCurrentShift.shift.endAt)}
                </span>
                <Badge
                  variant="outline"
                  className={cn(
                    'inline-flex items-center gap-1 border-transparent',
                    getStatusStyle(myCurrentShift.shift.status).badgeClass
                  )}
                >
                  <Activity className="h-3 w-3 shrink-0" />
                  {getStatusLabel(myCurrentShift.shift.status)}
                </Badge>
              </div>
              <div className="p-5">
                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                  {myCurrentShift.shift.assignments
                    .sort((a, b) => a.positionOrder - b.positionOrder)
                    .map((a) => (
                      <div
                        key={a.positionName}
                        className={cn(
                          'rounded-xl border px-4 py-3',
                          abbreviateName(a.userDisplayName)
                            ? 'border-border bg-background/50'
                            : 'border-dashed border-muted-foreground/40 bg-muted/30'
                        )}
                      >
                        <div className="text-xs font-medium text-muted-foreground uppercase tracking-wide">
                          {a.positionName}
                        </div>
                        <div className="mt-0.5 min-h-[1.25rem]">
                          {abbreviateName(a.userDisplayName) ? (
                            <AssignmentChip
                              assignment={a}
                              currentUserHandle={user?.handle ?? null}
                            />
                          ) : (
                            <span className="text-xs italic text-muted-foreground/70">
                              Libre
                            </span>
                          )}
                        </div>
                      </div>
                    ))}
                </div>
              </div>
            </Card>
          </section>
        );
      case 'intervention_stats':
        return (
          <section key={id}>
            <div className="mb-4 flex items-center justify-between gap-2">
              <h2 className="text-lg font-semibold">Einsatzstatistik</h2>
              {canReadAlarms && (
                <Link
                  to="/interventionlist"
                  className="inline-flex items-center gap-0.5 text-sm font-medium text-primary hover:underline md:hidden"
                >
                  Alle
                  <ChevronRight className="h-4 w-4" />
                </Link>
              )}
            </div>
            <InterventionStatsCard
              stats={interventionStats}
              isLoading={statsLoading}
              error={statsError}
              canViewAll={canViewAll}
              entityNames={user?.entityNames ?? []}
            />
          </section>
        );
      case 'recent_interventions':
        return (
          <RecentInterventionsCard
            key={id}
            hours={user?.recentInterventionsHours ?? DEFAULT_RECENT_INTERVENTIONS_HOURS}
          />
        );
      case 'calendar':
        if (calendarsLoading || (!calendarsError && !hasCalendarEvents)) return null;
        return (
          <section key={id} className="min-w-0">
            <h2 className="mb-4 text-lg font-semibold">Kalender</h2>
            {calendarsError && (
              <Card>
                <CardContent className="px-5 py-4">
                  <Alert variant="destructive">
                    {calendarsError instanceof Error
                      ? calendarsError.message
                      : 'Kalender konnte nicht geladen werden'}
                  </Alert>
                </CardContent>
              </Card>
            )}
            {!calendarsError && (
              <Card className="h-full overflow-hidden">
                <CardContent className="max-h-[min(32rem,70vh)] overflow-y-auto p-5">
                  <CalendarEventsColumn
                    calendars={calendarFeeds}
                    title=""
                    variant="embedded"
                  />
                </CardContent>
              </Card>
            )}
          </section>
        );
      case 'rosters':
        return (
          <section key={id} className="min-w-0">
            <h2 className="mb-4 text-lg font-semibold">Status der Fahrzeuge</h2>
            {isLoading && (
              <Card>
                <CardContent className="flex items-center justify-center gap-2 py-12">
                  <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
                  <span className="text-sm text-muted-foreground">Wird geladen...</span>
                </CardContent>
              </Card>
            )}
            {error && (
              <Card>
                <CardContent className="px-5 py-4">
                  <Alert variant="destructive">
                    {error instanceof Error ? error.message : 'Fehler beim Laden'}
                  </Alert>
                </CardContent>
              </Card>
            )}
            {units && units.length === 0 && (
              <Card className="border-dashed">
                <CardContent className="flex flex-col items-center justify-center py-12 text-center">
                  <Car className="mx-auto h-12 w-12 text-muted-foreground/70" />
                  <p className="mt-3 text-sm text-muted-foreground">
                    Keine Fahrzeuge in deinen Einheiten
                  </p>
                </CardContent>
              </Card>
            )}
            {units && units.length > 0 && (
              <Card className="h-full w-full overflow-hidden p-0">
                <CardContent className="p-0">
                  <div className="overflow-x-auto">
                    <table className="w-full min-w-[280px] text-sm">
                      <thead>
                        <tr className="border-b border-border bg-muted/40">
                          <th className="px-5 py-3 text-left font-medium text-foreground">
                            Fahrzeug
                          </th>
                          <th className="px-5 py-3 text-center font-medium text-foreground">
                            Status
                          </th>
                        </tr>
                      </thead>
                      <tbody>
                        {units.map((u: UnitItem) => (
                          <tr
                            key={u.id}
                            className="border-b border-border last:border-0 hover:bg-muted/30"
                          >
                            <td className="px-5 py-3">
                              <Link
                                to="/rosters/$unitId"
                                params={{ unitId: u.id }}
                                className="flex items-center gap-2 font-medium text-foreground hover:underline"
                              >
                                <Car className="h-4 w-4 shrink-0 text-muted-foreground" />
                                {u.name}
                              </Link>
                            </td>
                            <td className="px-5 py-3 text-center">
                              {u.currentShiftStatus ? (
                                <Badge
                                  variant="outline"
                                  className={cn(
                                    'inline-flex items-center gap-1.5 border-transparent',
                                    getStatusStyle(u.currentShiftStatus).badgeClass
                                  )}
                                >
                                  <Activity className="h-3 w-3 shrink-0" />
                                  {getStatusLabel(u.currentShiftStatus)}
                                </Badge>
                              ) : (
                                <span className="text-muted-foreground text-xs">
                                  Keine aktive Schicht
                                </span>
                              )}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </CardContent>
              </Card>
            )}
          </section>
        );
      case 'activity_surveys':
        return <OpenSurveysWidget key={id} enabled={!!user} />;
      default:
        return null;
    }
  };

  return (
    <AppLayout>
      {/* Watermark: the hydrant centred on the right viewport edge, so only its left half shows. */}
      <OscarMark className="pointer-events-none fixed right-0 top-1/2 z-0 h-[min(85vh,120vw)] w-[min(85vh,120vw)] -translate-y-1/2 translate-x-1/2 text-primary opacity-[0.06] dark:opacity-[0.08]" />
      {/* Own stacking context so the cards paint above the fixed watermark. */}
      <div className="relative z-10 space-y-8">
        <WelcomeHeader name={user?.name || user?.handle} />
        {/* Pinned, not one of the configurable widgets. */}
        <OpenResponseRoundsWidget />
        {dashboardWidgets.map((widget) => renderWidget(widget.id))}
      </div>
    </AppLayout>
  );
}
