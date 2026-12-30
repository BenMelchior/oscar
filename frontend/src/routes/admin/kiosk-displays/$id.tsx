import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Link, useNavigate, useParams } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import {
  deleteKioskDisplay,
  getKioskDisplay,
  listKioskCalendars,
  rotateKioskDisplayToken,
  updateKioskDisplay,
  type KioskCalendarWindowModeDto,
  type KioskDisplayIcalFeedInputDto,
  type KioskThemeDto,
  type KioskUnitLayoutDto,
} from '@/lib/admin-api';
import { fetchUnits, type UnitItem } from '@/lib/api';
import { fetchMe } from '@/lib/auth';
import { KioskCalendarIcon } from '@/components/KioskCalendarIcon';
import { normalizeKioskCalendarColor } from '@/lib/kiosk-calendar-appearance';
import { ArrowLeft, Loader2, Trash2 } from 'lucide-react';

function buildKioskUrl(displayId: string, token: string): string {
  const base = typeof window !== 'undefined' ? window.location.origin : '';
  // Fragment, not query: it is never sent to a server, so no proxy or access log sees it.
  const q = new URLSearchParams({ token });
  return `${base}/kiosk/${displayId}#${q.toString()}`;
}

function mergeLayoutsForSelection(prev: KioskUnitLayoutDto[], selected: Set<string>): KioskUnitLayoutDto[] {
  const ids = new Set(selected);
  const kept = prev.filter((l) => ids.has(l.unitId));
  const have = new Set(kept.map((l) => l.unitId));
  const maxSo = kept.length > 0 ? Math.max(...kept.map((l) => l.sortOrder)) : -1;
  let nextSo = maxSo + 1;
  const out = [...kept];
  for (const id of selected) {
    if (!have.has(id)) {
      out.push({
        unitId: id,
        sortOrder: nextSo++,
        colSpan: 6,
        shiftsBeforeCurrent: null,
        shiftsAfterCurrent: null,
      });
      have.add(id);
    }
  }
  out.sort((a, b) => a.sortOrder - b.sortOrder || a.unitId.localeCompare(b.unitId));
  return out;
}

function SectionCard({
  title,
  description,
  children,
}: {
  title: string;
  description?: string;
  children: ReactNode;
}) {
  return (
    <Card>
      <CardHeader className="pb-4">
        <CardTitle className="text-base">{title}</CardTitle>
        {description ? <CardDescription>{description}</CardDescription> : null}
      </CardHeader>
      <CardContent className="space-y-4">{children}</CardContent>
    </Card>
  );
}

function SwitchRow({
  id,
  label,
  hint,
  checked,
  onCheckedChange,
  disabled,
}: {
  id: string;
  label: string;
  hint?: string;
  checked: boolean;
  onCheckedChange: (v: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <div className="flex items-start justify-between gap-4 rounded-lg border border-border/70 bg-muted/20 px-4 py-3">
      <div className="min-w-0 space-y-0.5">
        <Label htmlFor={id} className="cursor-pointer font-medium">
          {label}
        </Label>
        {hint ? <p className="text-xs text-muted-foreground">{hint}</p> : null}
      </div>
      <Switch
        id={id}
        checked={checked}
        onCheckedChange={onCheckedChange}
        disabled={disabled}
        className="mt-0.5 shrink-0"
      />
    </div>
  );
}

function ThemePicker({
  value,
  onChange,
}: {
  value: KioskThemeDto;
  onChange: (theme: KioskThemeDto) => void;
}) {
  return (
    <div className="inline-flex rounded-lg border border-border p-1">
      {(
        [
          ['light', 'Hell'],
          ['dark', 'Dunkel'],
          ['system', 'System'],
        ] as const
      ).map(([key, label]) => (
        <Button
          key={key}
          type="button"
          variant={value === key ? 'default' : 'ghost'}
          size="sm"
          onClick={() => onChange(key)}
        >
          {label}
        </Button>
      ))}
    </div>
  );
}

export function AdminKioskDisplayDetailPage() {
  const params = useParams({ strict: false, shouldThrow: false });
  const id = params?.id ?? '';
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const { data, isLoading, error } = useQuery({
    queryKey: ['admin', 'kiosk-displays', id],
    queryFn: () => getKioskDisplay(id),
    enabled: !!id,
  });

  const { data: units = [] } = useQuery({ queryKey: ['units'], queryFn: fetchUnits });
  const { data: allCalendars = [] } = useQuery({
    queryKey: ['admin', 'kiosk-calendars'],
    queryFn: listKioskCalendars,
  });
  const { data: me } = useQuery({ queryKey: ['me'], queryFn: fetchMe });
  const canViewAll = me?.permissions?.includes('rosters:view_all') ?? false;
  const [showAllUnits, setShowAllUnits] = useState(false);

  const pickerUnits: UnitItem[] =
    units.length && canViewAll && !showAllUnits && me?.entityNames?.length
      ? units.filter((u) => u.entityName && me.entityNames.includes(u.entityName))
      : units;

  const [name, setName] = useState('');
  const [title, setTitle] = useState('');
  const [shiftsBefore, setShiftsBefore] = useState(0);
  const [shiftsAfter, setShiftsAfter] = useState(2);
  const [showPositionNames, setShowPositionNames] = useState(true);
  const [showClock, setShowClock] = useState(true);
  const [showAlarms, setShowAlarms] = useState(true);
  const [alarmVisibleMinutes, setAlarmVisibleMinutes] = useState(15);
  const [showResponses, setShowResponses] = useState(true);
  const [refreshSec, setRefreshSec] = useState(45);
  const [theme, setTheme] = useState<KioskThemeDto>('dark');
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [unitLayouts, setUnitLayouts] = useState<KioskUnitLayoutDto[]>([]);
  const [calendarColWidth, setCalendarColWidth] = useState(35);
  const [calendarWindowMode, setCalendarWindowMode] = useState<KioskCalendarWindowModeDto>('days');
  const [calendarWindowDays, setCalendarWindowDays] = useState(14);
  const [calendarWindowEvents, setCalendarWindowEvents] = useState(20);
  const [icalFeedConfig, setIcalFeedConfig] = useState<KioskDisplayIcalFeedInputDto[]>([]);
  const [tokenDialog, setTokenDialog] = useState<string | null>(null);
  const dataLoadedRef = useRef(false);
  const skipLayoutMergeOnce = useRef(false);
  const showAllInitializedRef = useRef(false);

  useEffect(() => {
    dataLoadedRef.current = false;
    showAllInitializedRef.current = false;
  }, [id]);

  useEffect(() => {
    if (!data) return;
    setName(data.name);
    setTitle(data.settings.title ?? '');
    setShiftsBefore(data.settings.shiftsBeforeCurrent);
    setShiftsAfter(data.settings.shiftsAfterCurrent);
    setShowPositionNames(data.settings.showPositionNames);
    setShowClock(data.settings.showClock);
    setShowAlarms(data.settings.showAlarms ?? true);
    setAlarmVisibleMinutes(data.settings.alarmVisibleMinutes ?? 15);
    setShowResponses(data.settings.showResponses ?? true);
    setRefreshSec(data.settings.refreshIntervalSeconds);
    setTheme(data.settings.theme ?? 'dark');
    setSelected(new Set(data.unitIds));
    const lays =
      data.settings.unitLayouts?.length > 0
        ? data.settings.unitLayouts.map((l) => ({ ...l }))
        : data.unitIds.map((uid, i) => ({
            unitId: uid,
            sortOrder: i,
            colSpan: 6,
            shiftsBeforeCurrent: null,
            shiftsAfterCurrent: null,
          }));
    setUnitLayouts(lays);
    setCalendarColWidth(data.settings.calendarColumnWidthPercent ?? 35);
    setCalendarWindowMode(data.settings.calendarWindowMode ?? 'days');
    setCalendarWindowDays(data.settings.calendarWindowDays ?? 14);
    setCalendarWindowEvents(data.settings.calendarWindowEvents ?? 20);
    setIcalFeedConfig(
      (data.icalFeeds ?? []).map((f) => ({
        feedId: f.feedId,
        refreshIntervalSeconds: f.refreshIntervalSeconds,
        sortOrder: f.sortOrder,
      }))
    );
    dataLoadedRef.current = true;
    skipLayoutMergeOnce.current = true;
  }, [data]);

  useEffect(() => {
    if (!data || !units.length || !me || showAllInitializedRef.current) return;
    const myEntities = new Set(me.entityNames ?? []);
    const hasExternal = data.unitIds.some((uid) => {
      const u = units.find((x) => x.id === uid);
      return u?.entityName != null && !myEntities.has(u.entityName);
    });
    if (hasExternal) setShowAllUnits(true);
    showAllInitializedRef.current = true;
  }, [data, units, me]);

  const selectedKey = [...selected].sort().join(',');

  useEffect(() => {
    if (!dataLoadedRef.current) return;
    if (skipLayoutMergeOnce.current) {
      skipLayoutMergeOnce.current = false;
      return;
    }
    setUnitLayouts((prev) => mergeLayoutsForSelection(prev, selected));
  }, [selectedKey]);

  const saveMut = useMutation({
    mutationFn: () =>
      updateKioskDisplay(id, {
        name: name.trim(),
        unitIds: [...unitLayouts]
          .filter((l) => selected.has(l.unitId))
          .sort((a, b) => a.sortOrder - b.sortOrder || a.unitId.localeCompare(b.unitId))
          .map((l) => l.unitId),
        settings: {
          shiftsBeforeCurrent: shiftsBefore,
          shiftsAfterCurrent: shiftsAfter,
          showPositionNames,
          showClock,
          showAlarms,
          alarmVisibleMinutes,
          showResponses,
          title: title.trim() || null,
          refreshIntervalSeconds: refreshSec,
          theme,
          unitLayouts: [...unitLayouts]
            .filter((l) => selected.has(l.unitId))
            .sort((a, b) => a.sortOrder - b.sortOrder || a.unitId.localeCompare(b.unitId)),
          calendarColumnWidthPercent: calendarColWidth,
          calendarWindowMode,
          calendarWindowDays,
          calendarWindowEvents,
        },
        icalFeeds: [...icalFeedConfig].sort((a, b) => a.sortOrder - b.sortOrder || a.feedId.localeCompare(b.feedId)),
      }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'kiosk-displays'] });
      queryClient.invalidateQueries({ queryKey: ['admin', 'kiosk-displays', id] });
    },
  });

  const rotateMut = useMutation({
    mutationFn: () => rotateKioskDisplayToken(id),
    onSuccess: (res) => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'kiosk-displays'] });
      setTokenDialog(res.plaintextToken);
    },
  });

  const deleteMut = useMutation({
    mutationFn: () => deleteKioskDisplay(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'kiosk-displays'] });
      navigate({ to: '/admin/kiosk-displays' });
    },
  });

  function toggleUnit(uid: string) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(uid)) next.delete(uid);
      else next.add(uid);
      return next;
    });
  }

  function patchLayout(unitId: string, patch: Partial<KioskUnitLayoutDto>) {
    setUnitLayouts((rows) => rows.map((r) => (r.unitId === unitId ? { ...r, ...patch } : r)));
  }

  function isFeedSelected(feedId: string): boolean {
    return icalFeedConfig.some((f) => f.feedId === feedId);
  }

  function toggleFeed(feedId: string) {
    setIcalFeedConfig((prev) => {
      if (prev.some((f) => f.feedId === feedId)) {
        return prev.filter((f) => f.feedId !== feedId);
      }
      const maxSo = prev.length > 0 ? Math.max(...prev.map((f) => f.sortOrder)) : -1;
      return [...prev, { feedId, refreshIntervalSeconds: 300, sortOrder: maxSo + 1 }];
    });
  }

  function patchFeedConfig(feedId: string, patch: Partial<KioskDisplayIcalFeedInputDto>) {
    setIcalFeedConfig((rows) => rows.map((r) => (r.feedId === feedId ? { ...r, ...patch } : r)));
  }

  async function copyText(text: string) {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      /* ignore */
    }
  }

  const selectedLayouts = useMemo(
    () =>
      [...unitLayouts]
        .filter((l) => selected.has(l.unitId))
        .sort((a, b) => a.sortOrder - b.sortOrder || a.unitId.localeCompare(b.unitId)),
    [unitLayouts, selected]
  );

  if (!id) {
    return (
      <AppLayout>
        <p className="text-muted-foreground">Ungültige ID.</p>
      </AppLayout>
    );
  }

  return (
    <AppLayout>
      <div className="space-y-8">
        <div className="space-y-4">
          <Button variant="ghost" size="sm" className="-ml-2 w-fit" asChild>
            <Link to="/admin/kiosk-displays">
              <ArrowLeft className="mr-2 h-4 w-4" />
              Zurück zur Übersicht
            </Link>
          </Button>
          <PageHeader
            title={name.trim() || data?.name || 'Kiosk-Anzeige'}
          />
        </div>

        {isLoading ? (
          <div className="flex items-center gap-2 py-12 text-muted-foreground">
            <Loader2 className="h-5 w-5 animate-spin" />
            Laden …
          </div>
        ) : error ? (
          <p className="text-destructive">{error instanceof Error ? error.message : 'Fehler'}</p>
        ) : data ? (
          <form
            className="space-y-8"
            onSubmit={(e) => {
              e.preventDefault();
              saveMut.mutate();
            }}
          >
            <div className="grid gap-8 lg:grid-cols-12">
              <div className="space-y-6 lg:col-span-8">
                <SectionCard
                  title="Allgemein"
                  description="Name und Darstellung der Kiosk-Seite."
                >
                  <div className="grid gap-4 sm:grid-cols-2">
                    <div className="sm:col-span-2">
                      <Label htmlFor="e-name">Name *</Label>
                      <Input
                        id="e-name"
                        value={name}
                        onChange={(e) => setName(e.target.value)}
                        required
                      />
                    </div>
                    <div className="sm:col-span-2">
                      <Label htmlFor="e-title">Titel auf dem Bildschirm (optional)</Label>
                      <Input
                        id="e-title"
                        value={title}
                        onChange={(e) => setTitle(e.target.value)}
                        placeholder="Leer = Anzeigename"
                      />
                    </div>
                    <div>
                      <Label>Design</Label>
                      <div className="mt-2">
                        <ThemePicker value={theme} onChange={setTheme} />
                      </div>
                      <p className="mt-1.5 text-xs text-muted-foreground">
                        Gilt nur für die öffentliche Kiosk-URL.
                      </p>
                    </div>
                    <div>
                      <Label htmlFor="e-refresh">Aktualisierung (Sekunden)</Label>
                      <Input
                        id="e-refresh"
                        type="number"
                        min={15}
                        max={120}
                        value={refreshSec}
                        onChange={(e) => setRefreshSec(Number(e.target.value) || 45)}
                      />
                      <p className="mt-1 text-xs text-muted-foreground">15–120 Sekunden</p>
                    </div>
                  </div>
                </SectionCard>

                <SectionCard
                  title="Anzeige"
                  description="Was auf dem Kiosk sichtbar ist."
                >
                  <div className="space-y-3">
                    <SwitchRow
                      id="e-pos"
                      label="Positionsnamen"
                      checked={showPositionNames}
                      onCheckedChange={setShowPositionNames}
                    />
                    <SwitchRow
                      id="e-clock"
                      label="Uhrzeit"
                      checked={showClock}
                      onCheckedChange={setShowClock}
                    />
                    <SwitchRow
                      id="e-alarms"
                      label="Alarme anzeigen"
                      checked={showAlarms}
                      onCheckedChange={setShowAlarms}
                    />
                    <SwitchRow
                      id="e-responses"
                      label="Rückmeldungen anzeigen"
                      hint="Wer kommt, beim aktiven Alarm."
                      checked={showResponses}
                      onCheckedChange={setShowResponses}
                      disabled={!showAlarms}
                    />
                  </div>
                  <div>
                    <Label htmlFor="e-alarm-min">Alarm sichtbar (Minuten)</Label>
                    <Input
                      id="e-alarm-min"
                      type="number"
                      min={1}
                      max={120}
                      disabled={!showAlarms}
                      value={alarmVisibleMinutes}
                      onChange={(e) => setAlarmVisibleMinutes(Number(e.target.value) || 15)}
                      className="max-w-[8rem]"
                    />
                  </div>
                </SectionCard>

                <SectionCard
                  title="Dienstpläne"
                  description="Einheiten, Schichtfenster und Anordnung auf dem Bildschirm."
                >
                  <div className="grid gap-4 sm:grid-cols-2">
                    <div>
                      <Label htmlFor="e-before">Schichten vor „jetzt“</Label>
                      <Input
                        id="e-before"
                        type="number"
                        min={0}
                        max={20}
                        value={shiftsBefore}
                        onChange={(e) => setShiftsBefore(Number(e.target.value) || 0)}
                      />
                    </div>
                    <div>
                      <Label htmlFor="e-after">Schichten nach „jetzt“</Label>
                      <Input
                        id="e-after"
                        type="number"
                        min={0}
                        max={20}
                        value={shiftsAfter}
                        onChange={(e) => setShiftsAfter(Number(e.target.value) || 0)}
                      />
                    </div>
                  </div>

                  <div>
                    <Label>Einheiten *</Label>
                    {canViewAll ? (
                      <div className="mt-2 mb-2 flex items-center gap-2">
                        <Switch
                          id="e-show-all"
                          checked={showAllUnits}
                          onCheckedChange={setShowAllUnits}
                        />
                        <Label htmlFor="e-show-all" className="cursor-pointer text-sm font-normal">
                          Alle Fahrzeuge anzeigen
                        </Label>
                      </div>
                    ) : null}
                    <div className="mt-2 max-h-48 overflow-y-auto rounded-lg border border-border p-2 text-sm">
                      {pickerUnits.map((u) => (
                        <label key={u.id} className="flex cursor-pointer items-center gap-2 rounded px-1 py-1 hover:bg-muted/50">
                          <input
                            type="checkbox"
                            checked={selected.has(u.id)}
                            onChange={() => toggleUnit(u.id)}
                          />
                          <span>
                            {u.name}
                            {showAllUnits && u.entityName ? (
                              <span className="ml-1 text-muted-foreground">({u.entityName})</span>
                            ) : null}
                          </span>
                        </label>
                      ))}
                    </div>
                  </div>

                  {selectedLayouts.length > 0 ? (
                    <div>
                      <Label className="mb-2 block">Anordnung pro Einheit</Label>
                      <p className="mb-3 text-xs text-muted-foreground">
                        Sortierung (kleinere Zahl = weiter links). Schichten vor/nach leer = globale Werte oben.
                      </p>
                      <div className="overflow-x-auto rounded-lg border border-border">
                        <table className="w-full min-w-[640px] border-collapse text-sm">
                          <thead>
                            <tr className="border-b border-border bg-muted/40 text-left text-muted-foreground">
                              <th className="px-3 py-2 font-medium">Einheit</th>
                              <th className="px-3 py-2 font-medium">Sort.</th>
                              <th className="px-3 py-2 font-medium">Breite</th>
                              <th className="px-3 py-2 font-medium">Vor</th>
                              <th className="px-3 py-2 font-medium">Nach</th>
                            </tr>
                          </thead>
                          <tbody>
                            {selectedLayouts.map((layout) => {
                              const unit = units.find((u) => u.id === layout.unitId);
                              return (
                                <tr key={layout.unitId} className="border-b border-border/60">
                                  <td className="px-3 py-2 font-medium">{unit?.name ?? layout.unitId}</td>
                                  <td className="px-3 py-2">
                                    <Input
                                      className="h-8 w-20"
                                      type="number"
                                      value={layout.sortOrder}
                                      onChange={(e) =>
                                        patchLayout(layout.unitId, {
                                          sortOrder: Number(e.target.value) || 0,
                                        })
                                      }
                                    />
                                  </td>
                                  <td className="px-3 py-2">
                                    <select
                                      className="flex h-8 w-full min-w-[5rem] rounded-md border border-input bg-background px-2 text-sm"
                                      value={Math.min(12, Math.max(1, layout.colSpan))}
                                      onChange={(e) =>
                                        patchLayout(layout.unitId, {
                                          colSpan: Number(e.target.value) || 6,
                                        })
                                      }
                                    >
                                      {Array.from({ length: 12 }, (_, i) => i + 1).map((n) => (
                                        <option key={n} value={n}>
                                          {n} / 12
                                        </option>
                                      ))}
                                    </select>
                                  </td>
                                  <td className="px-3 py-2">
                                    <Input
                                      className="h-8 w-20"
                                      type="number"
                                      min={0}
                                      max={20}
                                      placeholder="—"
                                      value={layout.shiftsBeforeCurrent ?? ''}
                                      onChange={(e) => {
                                        const v = e.target.value;
                                        patchLayout(layout.unitId, {
                                          shiftsBeforeCurrent: v === '' ? null : Number(v),
                                        });
                                      }}
                                    />
                                  </td>
                                  <td className="px-3 py-2">
                                    <Input
                                      className="h-8 w-20"
                                      type="number"
                                      min={0}
                                      max={20}
                                      placeholder="—"
                                      value={layout.shiftsAfterCurrent ?? ''}
                                      onChange={(e) => {
                                        const v = e.target.value;
                                        patchLayout(layout.unitId, {
                                          shiftsAfterCurrent: v === '' ? null : Number(v),
                                        });
                                      }}
                                    />
                                  </td>
                                </tr>
                              );
                            })}
                          </tbody>
                        </table>
                      </div>
                    </div>
                  ) : (
                    <p className="text-sm text-muted-foreground">Mindestens eine Einheit auswählen.</p>
                  )}
                </SectionCard>

                <SectionCard
                  title="Kalender"
                  description="Optionale Kalenderspalte neben den Dienstplänen."
                >
                  <div className="grid gap-4 sm:grid-cols-2">
                    <div>
                      <Label htmlFor="e-cal-width">Spaltenbreite (%)</Label>
                      <Input
                        id="e-cal-width"
                        type="number"
                        min={15}
                        max={60}
                        value={calendarColWidth}
                        onChange={(e) => setCalendarColWidth(Number(e.target.value) || 35)}
                      />
                      <p className="mt-1 text-xs text-muted-foreground">15–60 %</p>
                    </div>
                    <div>
                      <Label>Fenster</Label>
                      <div className="mt-2 inline-flex rounded-lg border border-border p-1">
                        <Button
                          type="button"
                          variant={calendarWindowMode === 'days' ? 'default' : 'ghost'}
                          size="sm"
                          onClick={() => setCalendarWindowMode('days')}
                        >
                          Tage
                        </Button>
                        <Button
                          type="button"
                          variant={calendarWindowMode === 'events' ? 'default' : 'ghost'}
                          size="sm"
                          onClick={() => setCalendarWindowMode('events')}
                        >
                          Ereignisse
                        </Button>
                      </div>
                    </div>
                    {calendarWindowMode === 'days' ? (
                      <div>
                        <Label htmlFor="e-cal-days">Nächste Tage</Label>
                        <Input
                          id="e-cal-days"
                          type="number"
                          min={1}
                          max={30}
                          value={calendarWindowDays}
                          onChange={(e) => setCalendarWindowDays(Number(e.target.value) || 14)}
                        />
                      </div>
                    ) : (
                      <div>
                        <Label htmlFor="e-cal-events">Anzahl Ereignisse</Label>
                        <Input
                          id="e-cal-events"
                          type="number"
                          min={1}
                          max={100}
                          value={calendarWindowEvents}
                          onChange={(e) => setCalendarWindowEvents(Number(e.target.value) || 20)}
                        />
                      </div>
                    )}
                  </div>

                  <div>
                    <Label className="mb-2 block">Quellen</Label>
                    {allCalendars.length === 0 ? (
                      <p className="text-sm text-muted-foreground">
                        Noch keine externen iCal-Kalender. Unter{' '}
                        <Link to="/admin/calendars" className="text-primary underline">
                          Kalender
                        </Link>{' '}
                        anlegen.
                      </p>
                    ) : (
                      <div className="space-y-2">
                        {allCalendars.map((cal) => {
                          const selectedFeed = icalFeedConfig.find((f) => f.feedId === cal.id);
                          return (
                            <div
                              key={cal.id}
                              className="rounded-lg border border-border/80 bg-muted/20 p-3"
                            >
                              <label className="flex cursor-pointer items-center gap-2">
                                <input
                                  type="checkbox"
                                  checked={isFeedSelected(cal.id)}
                                  onChange={() => toggleFeed(cal.id)}
                                />
                                <span
                                  className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-border/80"
                                  style={{
                                    backgroundColor: `${normalizeKioskCalendarColor(cal.color)}22`,
                                    color: normalizeKioskCalendarColor(cal.color),
                                  }}
                                >
                                  <KioskCalendarIcon icon={cal.icon} className="h-3.5 w-3.5" />
                                </span>
                                <span className="font-medium">{cal.name}</span>
                              </label>
                              {selectedFeed ? (
                                <div className="mt-3 grid gap-3 sm:grid-cols-2 pl-6">
                                  <div>
                                    <Label className="text-xs">Aktualisierung (s)</Label>
                                    <Input
                                      className="mt-1 h-8"
                                      type="number"
                                      min={60}
                                      max={3600}
                                      value={selectedFeed.refreshIntervalSeconds}
                                      onChange={(e) =>
                                        patchFeedConfig(cal.id, {
                                          refreshIntervalSeconds: Number(e.target.value) || 300,
                                        })
                                      }
                                    />
                                  </div>
                                  <div>
                                    <Label className="text-xs">Reihenfolge</Label>
                                    <Input
                                      className="mt-1 h-8 w-24"
                                      type="number"
                                      value={selectedFeed.sortOrder}
                                      onChange={(e) =>
                                        patchFeedConfig(cal.id, {
                                          sortOrder: Number(e.target.value) || 0,
                                        })
                                      }
                                    />
                                  </div>
                                </div>
                              ) : null}
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                </SectionCard>
              </div>

              <div className="space-y-6 lg:col-span-4">
                <SectionCard
                  title="Zugang"
                  description="Link für den Bildschirm im Gerät."
                >
                  <p className="text-sm text-muted-foreground">
                    Der Token wird nur bei Erstellung oder „Token erneuern“ angezeigt. Nach Erneuerung sind alte Links
                    ungültig.
                  </p>
                  <Button
                    type="button"
                    variant="secondary"
                    className="w-full"
                    disabled={rotateMut.isPending}
                    onClick={() => rotateMut.mutate()}
                  >
                    {rotateMut.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                    Token erneuern
                  </Button>
                </SectionCard>

                <Card className="border-destructive/40">
                  <CardHeader className="pb-4">
                    <CardTitle className="text-base text-destructive">Gefahrenzone</CardTitle>
                    <CardDescription>Diese Aktion kann nicht rückgängig gemacht werden.</CardDescription>
                  </CardHeader>
                  <CardContent>
                    <Button
                      type="button"
                      variant="destructive"
                      className="w-full"
                      disabled={deleteMut.isPending}
                      onClick={() => {
                        if (window.confirm('Diese Kiosk-Anzeige wirklich löschen?')) deleteMut.mutate();
                      }}
                    >
                      <Trash2 className="mr-2 h-4 w-4" />
                      Anzeige löschen
                    </Button>
                  </CardContent>
                </Card>
              </div>
            </div>

            <div className="sticky bottom-0 z-10 -mx-1 flex flex-wrap items-center gap-3 rounded-xl border border-border bg-card/95 px-4 py-3 shadow-sm backdrop-blur supports-[backdrop-filter]:bg-card/80">
              <Button type="submit" disabled={saveMut.isPending}>
                {saveMut.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                Änderungen speichern
              </Button>
              {saveMut.isError ? (
                <p className="text-sm text-destructive">
                  {saveMut.error instanceof Error ? saveMut.error.message : 'Fehler beim Speichern'}
                </p>
              ) : null}
              {saveMut.isSuccess ? (
                <p className="text-sm text-green-700 dark:text-green-400">Gespeichert.</p>
              ) : null}
            </div>
          </form>
        ) : null}
      </div>
      <Dialog open={!!tokenDialog} onOpenChange={(o) => !o && setTokenDialog(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Neuer Kiosk-Link</DialogTitle>
          </DialogHeader>
          {tokenDialog ? (
            <div className="space-y-3">
              <p className="text-sm text-muted-foreground">
                Kopieren Sie diese URL und hinterlegen Sie sie auf dem Bildschirmgerät (Lesezeichen oder Startseite).
              </p>
              <Input readOnly value={buildKioskUrl(id, tokenDialog)} className="font-mono text-xs" />
              <Button type="button" onClick={() => void copyText(buildKioskUrl(id, tokenDialog))}>
                URL kopieren
              </Button>
            </div>
          ) : null}
        </DialogContent>
      </Dialog>
    </AppLayout>
  );
}
