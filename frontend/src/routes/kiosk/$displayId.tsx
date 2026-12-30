import { useQuery } from '@tanstack/react-query';
import { useParams, useSearch } from '@tanstack/react-router';
import { useEffect, useLayoutEffect, useMemo, useState } from 'react';
import {
  fetchKioskActiveAlarm,
  fetchKioskCalendars,
  fetchKioskRosters,
  KIOSK_ALARM_POLL_MS,
  kioskColSpanForUnit,
  type KioskActiveAlarm,
  type KioskCalendarsPayload,
  type KioskRostersPayload,
  type KioskTheme,
  type LastInterventionSummary,
  type RosterAssignment,
  type UnitRoster,
} from '@/lib/api';
import { KioskCalendarColumn } from '@/components/KioskCalendarColumn';
import { kioskAnchorShiftIndex, useNowTick } from '@/lib/roster-time';
import { restoreStoredDocumentTheme, setKioskDocumentTheme } from '@/lib/theme';
import {
  abbreviateName,
  assignmentForPosition,
  positionColumnsForShifts,
} from '@/lib/roster-positions';
import { getStatusLabel, getStatusStyle } from '@/lib/roster-status';
import { cn } from '@/lib/utils';
import { Badge } from '@/components/ui/badge';
import { KioskAlarmMaps } from '@/components/KioskAlarmMaps';
import { KioskAlarmResponses } from '@/components/kiosk/KioskAlarmResponses';
import { Home, Loader2, AlertCircle, Shield } from 'lucide-react';

function getSystemTheme(): 'light' | 'dark' {
  return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

function useResolvedKioskTheme(theme: KioskTheme): 'light' | 'dark' {
  const [resolved, setResolved] = useState<'light' | 'dark'>(() =>
    theme === 'system' ? getSystemTheme() : theme
  );

  useEffect(() => {
    if (theme !== 'system') {
      setResolved(theme);
      return;
    }
    setResolved(getSystemTheme());
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const handleChange = () => setResolved(mq.matches ? 'dark' : 'light');
    mq.addEventListener('change', handleChange);
    return () => mq.removeEventListener('change', handleChange);
  }, [theme]);

  return resolved;
}

function KioskShell({
  children,
  theme = 'dark',
  className,
}: {
  children: React.ReactNode;
  theme?: KioskTheme;
  className?: string;
}) {
  const resolved = useResolvedKioskTheme(theme);

  useLayoutEffect(() => {
    setKioskDocumentTheme(resolved);
    return () => restoreStoredDocumentTheme();
  }, [resolved]);

  return (
    <div className={cn('kiosk-display min-h-screen bg-background text-foreground', className)}>{children}</div>
  );
}

function formatTimeRange(start: string, end: string): string {
  const s = new Date(start).toLocaleTimeString('fr-LU', { hour: '2-digit', minute: '2-digit' });
  const e = new Date(end).toLocaleTimeString('fr-LU', { hour: '2-digit', minute: '2-digit' });
  return `${s} – ${e}`;
}

function formatKioskTime(date: Date): string {
  const h = String(date.getHours()).padStart(2, '0');
  const m = String(date.getMinutes()).padStart(2, '0');
  return `${h}:${m}`;
}

function formatKioskDate(date: Date): string {
  const d = String(date.getDate()).padStart(2, '0');
  const mo = String(date.getMonth() + 1).padStart(2, '0');
  const y = date.getFullYear();
  return `${d}/${mo}/${y}`;
}

function formatAlarmDateTime(alarmDatetime: string): string | null {
  const d = new Date(alarmDatetime);
  if (Number.isNaN(d.getTime())) return null;
  const h = String(d.getHours()).padStart(2, '0');
  const m = String(d.getMinutes()).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  const mo = String(d.getMonth() + 1).padStart(2, '0');
  const y = d.getFullYear();
  return `${day}/${mo}/${y} · ${h}:${m}`;
}

function formatAlarmHeaderAddress(intervention: LastInterventionSummary): string | null {
  const parts = [intervention.targetStreet?.trim(), intervention.targetLocality?.trim()].filter(Boolean);
  return parts.length > 0 ? parts.join(', ') : null;
}

function formatAlarmHeaderSubAddress(intervention: LastInterventionSummary): string | null {
  const parts = [intervention.targetMunicipality?.trim(), intervention.targetRegion?.trim()].filter(Boolean);
  return parts.length > 0 ? parts.join(', ') : null;
}

function formatLastIntervention(intervention: LastInterventionSummary): string {
  const parts: string[] = [];
  if (intervention.alarmDatetime) {
    const formatted = formatAlarmDateTime(intervention.alarmDatetime);
    if (formatted) parts.push(formatted);
  }
  if (intervention.keyword?.trim()) parts.push(intervention.keyword.trim());
  if (intervention.targetLocality?.trim()) parts.push(intervention.targetLocality.trim());
  return parts.length > 0 ? parts.join(' · ') : intervention.incidentNumber;
}

function PersonName({ assignment }: { assignment: RosterAssignment | undefined }) {
  if (!assignment?.userDisplayName) {
    return <span className="inline-block min-h-[1.1em]" aria-hidden />;
  }
  const label = abbreviateName(assignment.userDisplayName);
  return (
    <span className="flex min-w-0 w-full items-center gap-1" title={assignment.userDisplayName}>
      {assignment.isBarracked && !assignment.asProfessional ? (
        <Home className="h-[1em] w-[1em] shrink-0 text-foreground" aria-label="Caserné" />
      ) : null}
      {assignment.asProfessional ? (
        <Shield className="h-[1em] w-[1em] shrink-0 text-foreground" aria-label="Professionnel" />
      ) : null}
      <span className="kiosk-person-name min-w-0 truncate">{label}</span>
    </span>
  );
}

function RosterCard({
  roster,
  now,
  showPositionNames,
  colSpan,
  embedded = false,
}: {
  roster: UnitRoster;
  now: Date;
  showPositionNames: boolean;
  colSpan?: number;
  embedded?: boolean;
}) {
  const columns = useMemo(() => positionColumnsForShifts(roster.shifts), [roster.shifts]);
  const anchorIndex = useMemo(() => kioskAnchorShiftIndex(roster.shifts, now), [roster.shifts, now]);
  const span = Math.min(12, Math.max(1, colSpan ?? 12));

  return (
    <section
      className={cn(
        'flex h-fit w-full min-h-0 min-w-0 flex-col overflow-hidden rounded-xl border-2 border-border bg-card shadow-md',
        embedded && 'shrink-0'
      )}
      style={embedded ? undefined : { gridColumn: `span ${span} / span ${span}` }}
    >
      <header className="flex shrink-0 flex-wrap items-center justify-between gap-x-3 gap-y-1 border-b border-border bg-muted px-3 py-2 text-foreground sm:px-4 sm:py-2.5">
        <h2 className="min-w-0 text-balance font-semibold tracking-tight" style={{ fontSize: 'clamp(0.95rem, 2vw, 1.25rem)' }}>
          {roster.unit.name}
        </h2>
        {roster.lastIntervention && !embedded ? (
          <p
            className="shrink-0 truncate text-right font-medium text-foreground"
            style={{ fontSize: 'clamp(0.75rem, 1.35vw, 0.9rem)' }}
            title={formatLastIntervention(roster.lastIntervention)}
          >
            {formatLastIntervention(roster.lastIntervention)}
          </p>
        ) : null}
      </header>
      <div className="min-w-0 overflow-x-auto">
        <table
          className="kiosk-roster w-full table-fixed border-collapse text-left text-foreground"
          style={{ fontSize: 'clamp(0.9rem, 1.55vw, 1.1rem)' }}
        >
          <colgroup>
            <col className="w-2" />
            <col className="w-[8rem]" />
            {columns.map((col) => (
              <col key={col} />
            ))}
          </colgroup>
          <tbody>
            {roster.shifts.map((shift, index) => {
              const current = index === anchorIndex;
              const statusStyle = getStatusStyle(shift.status);
              return (
                <tr
                  key={shift.id}
                  className={cn(
                    'border-b border-border transition-colors',
                    current ? 'kiosk-roster-row-current text-foreground' : 'kiosk-roster-row-other bg-card text-foreground'
                  )}
                >
                  <td className="sticky left-0 z-[1] relative w-2 p-0">
                    <span
                      className={cn(
                        'absolute inset-y-0 left-0 w-1.5',
                        statusStyle.badgeClass,
                        !current && 'opacity-90'
                      )}
                      aria-hidden
                    />
                  </td>
                  <td className={cn('whitespace-nowrap pl-2 pr-4 align-top tabular-nums', current ? 'py-2.5' : 'py-2')}>
                    <div className="flex flex-col gap-1">
                      <span className={cn('kiosk-time', current && 'font-bold')}>
                        {formatTimeRange(shift.startAt, shift.endAt)}
                      </span>
                      <Badge
                        className={cn('w-fit border-0 font-medium', statusStyle.badgeClass)}
                        style={{
                          fontSize: current ? 'clamp(0.7rem, 1.1vw, 0.85rem)' : 'clamp(0.65rem, 0.95vw, 0.78rem)',
                        }}
                      >
                        {getStatusLabel(shift.status)}
                      </Badge>
                    </div>
                  </td>
                  {columns.map((col, colIndex) => {
                    const a = assignmentForPosition(shift, col);
                    const showPosLabel = showPositionNames || current;
                    return (
                      <td
                        key={col}
                        className={cn(
                          'min-w-0 overflow-hidden',
                          current ? 'py-2.5' : 'py-2',
                          colIndex === 0 ? 'pl-3 pr-2' : 'px-2',
                          showPosLabel ? 'align-top' : 'align-middle',
                          current && 'font-semibold'
                        )}
                      >
                        {showPosLabel ? (
                          <div className="flex min-w-0 flex-col gap-1">
                            <span className="kiosk-position-label block truncate" title={col}>
                              {col}
                            </span>
                            <PersonName assignment={a} />
                          </div>
                        ) : (
                          <PersonName assignment={a} />
                        )}
                      </td>
                    );
                  })}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </section>
  );
}

export function KioskDisplayPage() {
  const params = useParams({ strict: false, shouldThrow: false });
  const search = useSearch({ strict: false, shouldThrow: false }) as { token?: string } | undefined;
  const displayId = params?.displayId ?? '';

  // F3: move the bearer token out of the address bar. It is captured once,
  // kept in sessionStorage (survives reloads of this tab), and scrubbed from
  // the URL so it doesn't show on screen, in history, or in screenshots.
  const [token] = useState(() => {
    // Links carry the token in the fragment; the query form is still read for older links.
    const fragmentToken = new URLSearchParams(window.location.hash.replace(/^#/, '')).get('token');
    const urlToken =
      fragmentToken?.trim() || (typeof search?.token === 'string' ? search.token.trim() : '');
    const storageKey = `oscar_kiosk_token_${displayId}`;
    if (urlToken) {
      try {
        sessionStorage.setItem(storageKey, urlToken);
      } catch {
        // Storage unavailable (e.g. blocked) — keep using the URL token in memory.
      }
      return urlToken;
    }
    try {
      return sessionStorage.getItem(storageKey) ?? '';
    } catch {
      return '';
    }
  });

  useEffect(() => {
    if (window.location.hash || (typeof search?.token === 'string' && search.token.length > 0)) {
      window.history.replaceState(null, '', window.location.pathname);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const now = useNowTick(1000);

  const rosterQuery = useQuery({
    queryKey: ['kiosk-rosters', displayId],
    queryFn: () => fetchKioskRosters(token),
    enabled: !!displayId && token.length > 0,
    refetchIntervalInBackground: true,
    refetchInterval: (q) => {
      const d = q.state.data as KioskRostersPayload | undefined;
      const secs = d?.display.settings.refreshIntervalSeconds ?? 45;
      return Math.max(15_000, Math.min(120_000, secs * 1000));
    },
  });

  const alarmQuery = useQuery({
    queryKey: ['kiosk-alarm', displayId],
    queryFn: () => fetchKioskActiveAlarm(token),
    enabled: !!displayId && token.length > 0,
    refetchIntervalInBackground: true,
    refetchInterval: KIOSK_ALARM_POLL_MS,
    staleTime: 0,
  });

  const calendarQuery = useQuery({
    queryKey: ['kiosk-calendars', displayId],
    queryFn: () => fetchKioskCalendars(token),
    enabled: !!displayId && token.length > 0,
    refetchIntervalInBackground: true,
    refetchInterval: (q) => {
      const d = q.state.data;
      const secs = d?.settings.minRefreshIntervalSeconds ?? 60;
      return Math.max(15_000, Math.min(3600_000, secs * 1000));
    },
  });

  const settings = rosterQuery.data?.display.settings;
  const kioskTheme = settings?.theme ?? 'dark';
  const headerTitle = settings?.title?.trim() || rosterQuery.data?.display.name || 'Dienstplan';

  if (!displayId) {
    return (
      <KioskShell className="flex items-center justify-center p-6">
        Ungültige Anzeige-Adresse.
      </KioskShell>
    );
  }

  if (!token) {
    return (
      <KioskShell className="flex flex-col items-center justify-center gap-3 p-6 text-center">
        <AlertCircle className="h-10 w-10 text-warning" />
        <h1 className="text-lg font-semibold text-foreground">Kiosk-Link unvollständig</h1>
        <p className="max-w-md text-muted-foreground">
          Diese Seite benötigt den Zugangstoken in der URL (Parameter <code className="rounded bg-muted px-1">token</code>
          ). Bitte die vollständige URL aus der Administration verwenden.
        </p>
      </KioskShell>
    );
  }

  if (rosterQuery.isLoading) {
    return (
      <KioskShell theme={kioskTheme} className="flex items-center justify-center gap-3">
        <Loader2 className="h-8 w-8 animate-spin" />
        <span style={{ fontSize: 'clamp(1rem, 2vw, 1.25rem)' }}>Laden …</span>
      </KioskShell>
    );
  }

  if (rosterQuery.isError) {
    return (
      <KioskShell theme={kioskTheme} className="flex flex-col items-center justify-center gap-3 p-6 text-center">
        <AlertCircle className="h-10 w-10 text-destructive" />
        <p className="text-destructive">{rosterQuery.error instanceof Error ? rosterQuery.error.message : 'Fehler'}</p>
      </KioskShell>
    );
  }

  const data = rosterQuery.data!;
  const showPositionNames = data.display.settings.showPositionNames;
  const showClock = data.display.settings.showClock;
  const showAlarms = data.display.settings.showAlarms;
  const activeAlarm: KioskActiveAlarm | null =
    showAlarms ? (alarmQuery.data?.activeAlarm ?? null) : null;
  // One roster per called unit, the linked shift first. A unit the display doesn't carry is
  // built from the alarm payload alone.
  const activeAlarmRosters: UnitRoster[] = (() => {
    if (!activeAlarm) return [];
    if (activeAlarm.calledShifts.length > 0) {
      return activeAlarm.calledShifts.map((cs) => {
        const roster = data.rosters.find(
          (r) => r.unit.id === cs.unitId || (!cs.unitId && r.unit.id === activeAlarm.unitId)
        );
        if (roster) return { ...roster, shifts: [cs.shift] };
        return {
          unit: {
            id: cs.unitId || activeAlarm.unitId,
            name: cs.unitName || activeAlarm.unitName,
            entityName: null,
            vehicleName: null,
            rosterType: null,
            currentShiftStatus: null,
          },
          shifts: [cs.shift],
        };
      });
    }
    const roster = data.rosters.find(
      (r) => r.unit.id === activeAlarm.unitId || r.unit.name === activeAlarm.unitName
    );
    if (!roster) return [];
    const shift =
      activeAlarm.calledShift ??
      (activeAlarm.intervention.rosterId
        ? roster.shifts.find((s) => s.id === activeAlarm.intervention.rosterId)
        : undefined);
    return shift ? [{ ...roster, shifts: [shift] }] : [];
  })();
  const activeAlarmAddress = activeAlarm ? formatAlarmHeaderAddress(activeAlarm.intervention) : null;
  const activeAlarmSubAddress = activeAlarm ? formatAlarmHeaderSubAddress(activeAlarm.intervention) : null;

  const calendarData: KioskCalendarsPayload | null = calendarQuery.data ?? null;
  const showCalendarColumn =
    !activeAlarm && (calendarData?.calendars.length ?? 0) > 0;
  const calendarWidthPercent = Math.min(
    60,
    Math.max(15, calendarData?.settings.calendarColumnWidthPercent ?? settings?.calendarColumnWidthPercent ?? 35)
  );

  return (
    <KioskShell theme={kioskTheme} className={cn('flex flex-col', activeAlarm ? 'bg-destructive/5' : 'bg-background')}>
      <header
        className={cn(
          'grid shrink-0 items-center gap-3 border-b px-4 py-3 sm:px-6 sm:py-4',
          activeAlarm ? 'grid-cols-[1fr_auto_1fr] border-destructive/30 bg-destructive text-destructive-foreground' : 'grid-cols-[1fr_auto] border-border bg-card'
        )}
      >
        {activeAlarm ? (
          <>
            <h1
              className="justify-self-start font-semibold tracking-tight"
              style={{ fontSize: 'clamp(2rem, 5vw, 3.5rem)' }}
            >
              {activeAlarm.intervention.keyword?.trim() || 'Alarme'}
            </h1>
            {activeAlarmAddress || activeAlarmSubAddress ? (
              <div className="justify-self-center text-center">
                {activeAlarmAddress ? (
                  <p
                    className="font-medium text-destructive-foreground/90"
                    style={{ fontSize: 'clamp(1.1rem, 2.8vw, 2rem)' }}
                  >
                    {activeAlarmAddress}
                  </p>
                ) : null}
                {activeAlarmSubAddress ? (
                  <p
                    className="text-destructive-foreground/70"
                    style={{ fontSize: 'clamp(0.85rem, 1.6vw, 1.15rem)' }}
                  >
                    {activeAlarmSubAddress}
                  </p>
                ) : null}
              </div>
            ) : (
              <div />
            )}
          </>
        ) : (
          <h1
            className="font-bold tracking-tight text-foreground"
            style={{ fontSize: 'clamp(1.1rem, 2.5vw, 1.75rem)' }}
          >
            {headerTitle}
          </h1>
        )}
        {showClock ? (
          <time
            dateTime={now.toISOString()}
            className={cn(
              'flex flex-col items-end justify-self-end tabular-nums leading-tight',
              activeAlarm ? 'text-destructive-foreground' : 'text-foreground'
            )}
          >
            <span style={{ fontSize: 'clamp(1.5rem, 3.2vw, 2.25rem)' }}>{formatKioskTime(now)}</span>
            <span
              className={activeAlarm ? 'text-destructive-foreground' : 'font-medium text-foreground'}
              style={{ fontSize: 'clamp(0.8rem, 1.4vw, 1rem)' }}
            >
              {formatKioskDate(now)}
            </span>
          </time>
        ) : activeAlarm ? (
          <div />
        ) : null}
      </header>
      <main
        className={cn(
          'mx-auto flex w-full max-w-[1920px] flex-1 flex-col min-h-0',
          activeAlarm ? '' : 'p-3 sm:p-4 md:p-6'
        )}
      >
        {activeAlarm ? (
          <div className="grid min-h-0 flex-1 grid-cols-2 gap-0">
            <KioskAlarmMaps intervention={activeAlarm.intervention} kioskToken={token} className="h-full min-h-0" />
            <div className="flex min-h-0 flex-col gap-3 overflow-hidden px-4 py-3 sm:px-6 sm:py-4">
              {activeAlarm.intervention.description?.trim() ? (
                <p
                  className="shrink-0 text-center text-foreground leading-relaxed"
                  style={{ fontSize: 'clamp(1.05rem, 2.2vw, 1.45rem)' }}
                >
                  {activeAlarm.intervention.description.trim()}
                </p>
              ) : null}
              {activeAlarmRosters.length > 0 || activeAlarm.responses ? (
                <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto">
                  {activeAlarmRosters.length > 0 ? (
                    <div
                      className={cn(
                        'grid gap-3',
                        activeAlarmRosters.length > 1 && '2xl:grid-cols-2'
                      )}
                    >
                      {activeAlarmRosters.map((roster) => (
                        <RosterCard
                          key={roster.shifts[0]?.id ?? roster.unit.id}
                          roster={roster}
                          now={now}
                          showPositionNames={showPositionNames}
                          embedded
                        />
                      ))}
                    </div>
                  ) : null}
                  {activeAlarm.responses ? (
                    <KioskAlarmResponses responses={activeAlarm.responses} />
                  ) : null}
                </div>
              ) : null}
            </div>
          </div>
        ) : showCalendarColumn && calendarData ? (
          <div className="flex min-h-0 flex-1 flex-row items-start gap-3 sm:gap-4">
            <div
              className="grid min-h-0 min-w-0 flex-1 content-start items-start gap-3 overflow-y-auto sm:gap-4"
              style={{ gridTemplateColumns: 'repeat(12, minmax(0, 1fr))' }}
            >
              {data.rosters.map((roster) => (
                <RosterCard
                  key={roster.unit.id}
                  roster={roster}
                  now={now}
                  showPositionNames={showPositionNames}
                  colSpan={kioskColSpanForUnit(data.display.settings, roster.unit.id)}
                />
              ))}
            </div>
            <KioskCalendarColumn data={calendarData} style={{ width: `${calendarWidthPercent}%` }} />
          </div>
        ) : (
          <div
            className="grid flex-1 content-start items-start gap-3 sm:gap-4"
            style={{ gridTemplateColumns: 'repeat(12, minmax(0, 1fr))' }}
          >
            {data.rosters.map((roster) => (
              <RosterCard
                key={roster.unit.id}
                roster={roster}
                now={now}
                showPositionNames={showPositionNames}
                colSpan={kioskColSpanForUnit(data.display.settings, roster.unit.id)}
              />
            ))}
          </div>
        )}
      </main>
    </KioskShell>
  );
}
