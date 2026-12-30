import { useEffect, useMemo, useState } from 'react';
import { Link, useNavigate, useSearch } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { ShiftContiguousBlockTable } from '@/components/ShiftContiguousBlockTable';
import { InterventionShiftMembers } from '@/components/internship/InterventionShiftMembers';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Label } from '@/components/ui/label';
import { fetchMe } from '@/lib/auth';
import {
  fetchMyActiveMemberInternships,
  fetchMyShifts,
  fetchReservedInterventionIds,
  fetchReservedShiftIds,
  fetchTraineeInterventions,
  type TraineeInterventionItem,
} from '@/lib/api';
import {
  blockCalendarAnchorIso,
  formatShiftDayHeading,
  groupContiguousShiftBlocks,
  sameLocalCalendarDay,
  sortShiftBlocksNewestFirst,
  toggleContiguousBlockRowSelection,
} from '@/lib/shift-blocks';
import {
  internshipRequiresCaptureChoice,
  isCaptureModeAllowedForInternship,
  resolveDefaultCaptureMode,
  type InternshipCaptureMode,
} from '@/lib/internship-capture';
import { cn } from '@/lib/utils';
import { Activity, ArrowLeft, ArrowRight, Loader2, Siren } from 'lucide-react';

const EMPTY_STRING_LIST: string[] = [];
const EMPTY_INTERVENTIONS: TraineeInterventionItem[] = [];

function formatInterventionDateTime(iso: string | null): string {
  if (!iso) return '—';
  return new Intl.DateTimeFormat('de-DE', {
    dateStyle: 'short',
    timeStyle: 'short',
  }).format(new Date(iso));
}

export function InternshipNewPage() {
  const navigate = useNavigate();
  const { memberInternshipId: memberInternshipIdParam = '' } = useSearch({
    strict: false,
  }) as { memberInternshipId?: string };

  const { data: user, isLoading: userLoading } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
  });

  const isTrainee = user?.permissions?.includes('internship_requests:self') ?? false;

  const { data: activeInternships = [], isLoading: internshipsLoading } = useQuery({
    queryKey: ['my-active-member-internships'],
    queryFn: fetchMyActiveMemberInternships,
    enabled: isTrainee,
  });

  const memberInternshipId = useMemo(() => {
    const fromSearch = memberInternshipIdParam.trim();
    if (fromSearch && activeInternships.some((item) => item.id === fromSearch)) {
      return fromSearch;
    }
    if (activeInternships.length === 1) {
      return activeInternships[0].id;
    }
    return user?.activeMemberInternship?.id ?? '';
  }, [memberInternshipIdParam, activeInternships, user?.activeMemberInternship?.id]);

  const selectedInternship = activeInternships.find((item) => item.id === memberInternshipId);

  const canChooseShifts = selectedInternship?.trackStandbyHours ?? false;
  const canChooseInterventions = selectedInternship?.trackIncidents ?? false;
  const requiresCaptureChoice = internshipRequiresCaptureChoice(
    canChooseShifts,
    canChooseInterventions
  );

  const [captureMode, setCaptureMode] = useState<InternshipCaptureMode>(() =>
    resolveDefaultCaptureMode(canChooseShifts, canChooseInterventions)
  );

  useEffect(() => {
    if (!selectedInternship) return;
    if (!requiresCaptureChoice) {
      const next = resolveDefaultCaptureMode(canChooseShifts, canChooseInterventions);
      setCaptureMode((prev) => (prev === next ? prev : next));
    }
  }, [memberInternshipId, canChooseShifts, canChooseInterventions, requiresCaptureChoice, selectedInternship]);

  const { data: shifts, isLoading: shiftsLoading, error: shiftsError } = useQuery({
    queryKey: ['my-shifts', 'completed_7d'],
    queryFn: () => fetchMyShifts('completed_7d'),
    enabled: !!memberInternshipId && captureMode === 'shifts',
  });

  const { data: interventionsData, isLoading: interventionsLoading, error: interventionsError } =
    useQuery({
      queryKey: ['trainee-interventions'],
      queryFn: fetchTraineeInterventions,
      enabled: !!memberInternshipId && captureMode === 'interventions',
    });
  const interventions = interventionsData ?? EMPTY_INTERVENTIONS;

  const { data: reservedShiftIdsData } = useQuery({
    queryKey: ['internship-reserved-shifts', memberInternshipId],
    queryFn: () => fetchReservedShiftIds(memberInternshipId),
    enabled: isTrainee && !!memberInternshipId && captureMode === 'shifts',
  });
  const reservedShiftIds = reservedShiftIdsData ?? EMPTY_STRING_LIST;

  const { data: reservedInterventionIdsData } = useQuery({
    queryKey: ['internship-reserved-interventions', memberInternshipId],
    queryFn: () => fetchReservedInterventionIds(memberInternshipId),
    enabled: isTrainee && !!memberInternshipId && captureMode === 'interventions',
  });
  const reservedInterventionIds = reservedInterventionIdsData ?? EMPTY_STRING_LIST;

  const reservedShiftIdsKey = reservedShiftIds.join(',');
  const reservedInterventionIdsKey = reservedInterventionIds.join(',');

  const reservedShiftIdSet = useMemo(
    () => new Set(reservedShiftIds),
    [reservedShiftIdsKey]
  );
  const reservedInterventionIdSet = useMemo(
    () => new Set(reservedInterventionIds),
    [reservedInterventionIdsKey]
  );

  const [selectedShiftIds, setSelectedShiftIds] = useState<Set<string>>(() => new Set());
  const [selectedInterventionId, setSelectedInterventionId] = useState('');

  const shiftBlocks = useMemo(() => {
    if (!shifts?.length) return [];
    const blocks = groupContiguousShiftBlocks(shifts);
    return sortShiftBlocksNewestFirst(blocks);
  }, [shifts]);

  const interventionsByDay = useMemo(() => {
    const groups = new Map<string, typeof interventions>();
    for (const intervention of interventions) {
      const key = intervention.alarmDatetime
        ? new Date(intervention.alarmDatetime).toISOString().slice(0, 10)
        : 'ohne-datum';
      const current = groups.get(key) ?? [];
      current.push(intervention);
      groups.set(key, current);
    }
    return [...groups.entries()].sort(([a], [b]) => b.localeCompare(a));
  }, [interventions]);

  useEffect(() => {
    if (!userLoading && !internshipsLoading && user && (!isTrainee || activeInternships.length === 0)) {
      navigate({ to: '/' });
    }
  }, [user, userLoading, internshipsLoading, isTrainee, activeInternships.length, navigate]);

  useEffect(() => {
    if (!memberInternshipId && !internshipsLoading && activeInternships.length > 1) {
      navigate({
        to: '/internship/requests',
        replace: true,
      });
    }
  }, [memberInternshipId, internshipsLoading, activeInternships.length, navigate]);

  useEffect(() => {
    if (reservedShiftIdsKey === '') return;
    setSelectedShiftIds((prev) => {
      const next = new Set([...prev].filter((id) => !reservedShiftIdSet.has(id)));
      return next.size === prev.size ? prev : next;
    });
  }, [reservedShiftIdsKey, reservedShiftIdSet]);

  useEffect(() => {
    if (reservedInterventionIdsKey === '') return;
    setSelectedInterventionId((prev) =>
      prev && reservedInterventionIdSet.has(prev) ? '' : prev
    );
  }, [reservedInterventionIdsKey, reservedInterventionIdSet]);

  useEffect(() => {
    setSelectedShiftIds((prev) => (prev.size === 0 ? prev : new Set()));
    setSelectedInterventionId((prev) => (prev === '' ? prev : ''));
  }, [captureMode, memberInternshipId]);

  const onContinue = () => {
    if (!memberInternshipId) return;
    if (
      !isCaptureModeAllowedForInternship(captureMode, canChooseShifts, canChooseInterventions)
    ) {
      return;
    }
    if (captureMode === 'shifts') {
      if (selectedShiftIds.size === 0) return;
      navigate({
        to: '/internship/new-request',
        search: {
          shiftIds: [...selectedShiftIds].join(','),
          memberInternshipId,
          captureMode: 'shifts',
        },
      });
      return;
    }
    if (!selectedInterventionId) return;
    navigate({
      to: '/internship/new-request',
      search: {
        interventionId: selectedInterventionId,
        memberInternshipId,
        captureMode: 'interventions',
      },
    });
  };

  const canContinue =
    captureMode === 'shifts' ? selectedShiftIds.size > 0 : !!selectedInterventionId;

  if (userLoading || internshipsLoading || !user || !isTrainee || !memberInternshipId) {
    return (
      <div className="flex items-center justify-center gap-2 py-16 text-muted-foreground">
        <Loader2 className="h-5 w-5 animate-spin" />
        Wird geladen…
      </div>
    );
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold tracking-tight">Neue Anfrage</h2>
          <p className="mt-1 text-sm text-muted-foreground">
            {selectedInternship
              ? requiresCaptureChoice
                ? `${selectedInternship.internshipName} · Wählen Sie zuerst Dienstschichten oder Einsätze.`
                : canChooseShifts
                  ? `${selectedInternship.internshipName} · Wählen Sie Schichten der letzten 7 Tage.`
                  : `${selectedInternship.internshipName} · Wählen Sie einen Einsatz der letzten 7 Tage.`
              : 'Wählen Sie Schichten oder Einsätze der letzten 7 Tage für eine neue Anfrage.'}
          </p>
        </div>
        <Button variant="outline" size="sm" asChild>
          <Link
            to="/internship/my-internships/$memberInternshipId"
            params={{ memberInternshipId }}
            className="gap-2"
          >
            <ArrowLeft className="h-4 w-4" />
            Zurück
          </Link>
        </Button>
      </div>

      {requiresCaptureChoice && (
        <Card>
          <CardContent className="space-y-3 p-6">
            <Label className="text-sm font-medium">Was möchten Sie erfassen?</Label>
            <div className="space-y-2" role="radiogroup" aria-label="Erfassungsart">
              <label
                className={cn(
                  'flex cursor-pointer items-center gap-3 rounded-xl border px-4 py-3.5 transition-colors',
                  captureMode === 'shifts'
                    ? 'border-primary bg-primary/10 shadow-sm ring-1 ring-primary/20'
                    : 'border-border bg-card hover:bg-muted/40'
                )}
              >
                <input
                  type="radio"
                  name="capture-mode"
                  className="h-4 w-4 shrink-0 accent-primary"
                  checked={captureMode === 'shifts'}
                  onChange={() => setCaptureMode('shifts')}
                />
                <span className="font-medium">Dienstschichten</span>
              </label>
              <label
                className={cn(
                  'flex cursor-pointer items-center gap-3 rounded-xl border px-4 py-3.5 transition-colors',
                  captureMode === 'interventions'
                    ? 'border-primary bg-primary/10 shadow-sm ring-1 ring-primary/20'
                    : 'border-border bg-card hover:bg-muted/40'
                )}
              >
                <input
                  type="radio"
                  name="capture-mode"
                  className="h-4 w-4 shrink-0 accent-primary"
                  checked={captureMode === 'interventions'}
                  onChange={() => setCaptureMode('interventions')}
                />
                <span className="font-medium">Einsätze</span>
              </label>
            </div>
          </CardContent>
        </Card>
      )}

      <div className="flex justify-end">
        <Button type="button" disabled={!canContinue} onClick={onContinue} className="gap-2">
          Weiter
          <ArrowRight className="h-4 w-4" />
        </Button>
      </div>

      {captureMode === 'shifts' && (
        <>
          {shiftsLoading && (
            <Card>
              <CardContent className="flex items-center justify-center gap-2 py-12">
                <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
                <span className="text-sm text-muted-foreground">Wird geladen...</span>
              </CardContent>
            </Card>
          )}
          {shiftsError && (
            <Card className="border-destructive/50">
              <CardContent className="py-6 text-sm text-destructive">
                {(shiftsError as Error).message}
              </CardContent>
            </Card>
          )}
          {!shiftsLoading && !shiftsError && (!shifts || shifts.length === 0) && (
            <Card className="border-dashed">
              <CardContent className="flex flex-col items-center justify-center py-12 text-center">
                <Activity className="mx-auto h-12 w-12 text-muted-foreground/70" />
                <p className="mt-3 text-sm text-muted-foreground">
                  Keine abgeschlossenen Schichten in den letzten 7 Tagen.
                </p>
              </CardContent>
            </Card>
          )}
          {!shiftsLoading &&
            !shiftsError &&
            shiftBlocks.map((block, i) => {
              const dayStart = blockCalendarAnchorIso(block);
              const prevDay = i > 0 ? blockCalendarAnchorIso(shiftBlocks[i - 1]) : null;
              const showDayHeading =
                i === 0 || (prevDay != null && !sameLocalCalendarDay(dayStart, prevDay));

              return (
                <div
                  key={block.segments.map((s) => s.shift.id).join('-')}
                  className="space-y-3"
                >
                  {showDayHeading && (
                    <div
                      className={cn(
                        'text-sm font-semibold capitalize text-foreground/90',
                        i > 0 && 'mt-8 border-t border-border pt-6'
                      )}
                      role="presentation"
                    >
                      {formatShiftDayHeading(dayStart)}
                    </div>
                  )}
                  <ShiftContiguousBlockTable
                    block={block}
                    highlightHandle={user.handle}
                    selectable
                    selectedShiftIds={selectedShiftIds}
                    disabledShiftIds={reservedShiftIdSet}
                    onToggleRowShiftIds={(ids) =>
                      setSelectedShiftIds((prev) =>
                        toggleContiguousBlockRowSelection(block, ids, prev)
                      )
                    }
                    onToggleEntireBlock={() =>
                      setSelectedShiftIds((prev) => {
                        const ids = block.segments
                          .map((s) => s.shift.id)
                          .filter((id) => !reservedShiftIdSet.has(id));
                        if (ids.length === 0) return prev;
                        if (ids.every((id) => prev.has(id))) {
                          const next = new Set(prev);
                          ids.forEach((id) => next.delete(id));
                          return next;
                        }
                        return new Set(ids);
                      })
                    }
                  />
                </div>
              );
            })}
        </>
      )}

      {captureMode === 'interventions' && (
        <>
          {interventionsLoading && (
            <Card>
              <CardContent className="flex items-center justify-center gap-2 py-12">
                <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
                <span className="text-sm text-muted-foreground">Wird geladen...</span>
              </CardContent>
            </Card>
          )}
          {interventionsError && (
            <Card className="border-destructive/50">
              <CardContent className="py-6 text-sm text-destructive">
                {(interventionsError as Error).message}
              </CardContent>
            </Card>
          )}
          {!interventionsLoading && !interventionsError && interventions.length === 0 && (
            <Card className="border-dashed">
              <CardContent className="flex flex-col items-center justify-center py-12 text-center">
                <Siren className="mx-auto h-12 w-12 text-muted-foreground/70" />
                <p className="mt-3 text-sm text-muted-foreground">
                  Keine Einsätze auf Ihren Schichten in den letzten 7 Tagen.
                </p>
              </CardContent>
            </Card>
          )}
          {!interventionsLoading &&
            !interventionsError &&
            interventionsByDay.map(([dayKey, items]) => (
              <div key={dayKey} className="space-y-3">
                <div className="text-sm font-semibold capitalize text-foreground/90">
                  {dayKey === 'ohne-datum'
                    ? 'Ohne Datum'
                    : formatShiftDayHeading(`${dayKey}T12:00:00`)}
                </div>
                <div className="space-y-2" role="radiogroup" aria-label="Einsatz">
                  {items.map((intervention) => {
                    const checked = selectedInterventionId === intervention.id;
                    const disabled = reservedInterventionIdSet.has(intervention.id);
                    return (
                      <label
                        key={intervention.id}
                        className={cn(
                          'flex cursor-pointer gap-3 rounded-xl border px-4 py-3.5 transition-colors',
                          disabled && 'cursor-not-allowed opacity-50',
                          checked
                            ? 'border-primary/40 bg-primary/5'
                            : 'border-border bg-card hover:bg-muted/40'
                        )}
                      >
                        <input
                          type="radio"
                          name="intervention"
                          className="mt-0.5 h-4 w-4 shrink-0 accent-primary"
                          checked={checked}
                          disabled={disabled}
                          onChange={() => setSelectedInterventionId(intervention.id)}
                        />
                        <div className="min-w-0 flex-1">
                          <div className="font-medium">
                            {intervention.keyword ?? intervention.description ?? intervention.incidentNumber}
                          </div>
                          <div className="mt-1 text-sm text-muted-foreground">
                            {formatInterventionDateTime(intervention.alarmDatetime)}
                            {' · '}
                            {intervention.targetLocality ??
                              intervention.targetMunicipality ??
                              intervention.unitName}
                          </div>
                          <InterventionShiftMembers
                            members={intervention.shiftMembers}
                            highlightHandle={user.handle}
                          />
                        </div>
                      </label>
                    );
                  })}
                </div>
              </div>
            ))}
        </>
      )}

      <div className="flex justify-end">
        <Button type="button" disabled={!canContinue} onClick={onContinue} className="gap-2">
          Weiter
          <ArrowRight className="h-4 w-4" />
        </Button>
      </div>
    </div>
  );
}
