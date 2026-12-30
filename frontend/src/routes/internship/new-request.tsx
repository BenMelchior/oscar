import { useEffect, useMemo, useRef, useState } from 'react';
import { Link, useNavigate, useSearch } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ShiftContiguousBlockTable } from '@/components/ShiftContiguousBlockTable';
import { InterventionShiftMembers } from '@/components/internship/InterventionShiftMembers';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { fetchMe } from '@/lib/auth';
import {
  createInternshipRequest,
  fetchActiveTemplatePoints,
  fetchInternshipPreceptorCandidates,
  fetchMyActiveMemberInternships,
  fetchMyShifts,
  fetchReservedInterventionIds,
  fetchReservedShiftIds,
  fetchTraineeInterventions,
  type InternshipPreceptorCandidate,
  type TemplateEvaluationPoint,
  type TraineeInterventionItem,
} from '@/lib/api';
import {
  blockCalendarAnchorIso,
  formatShiftDayHeading,
  formatTotalShiftHours,
  groupContiguousShiftBlocks,
  sameLocalCalendarDay,
  sortShiftBlocksEarliestFirst,
} from '@/lib/shift-blocks';
import {
  isCaptureModeAllowedForInternship,
  type InternshipCaptureMode,
} from '@/lib/internship-capture';
import { cn } from '@/lib/utils';
import { ArrowLeft, BookOpen, Calendar, Loader2, Send, Siren, UserCircle } from 'lucide-react';

const EMPTY_STRING_LIST: string[] = [];

const EMPTY_INTERVENTIONS: TraineeInterventionItem[] = [];
const EMPTY_TEMPLATE_POINTS: TemplateEvaluationPoint[] = [];
const EMPTY_PRECEPTOR_CANDIDATES: InternshipPreceptorCandidate[] = [];

function formatInterventionDateTime(iso: string | null): string {
  if (!iso) return '—';
  return new Intl.DateTimeFormat('de-DE', {
    dateStyle: 'short',
    timeStyle: 'short',
  }).format(new Date(iso));
}

export function InternshipNewRequestPage() {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const {
    shiftIds: shiftIdsParam = '',
    interventionId: interventionIdParam = '',
    interventionIds: interventionIdsParam = '',
    memberInternshipId: memberInternshipIdParam = '',
    captureMode: captureModeParam = 'shifts',
  } = useSearch({ strict: false }) as {
    shiftIds?: string;
    interventionId?: string;
    interventionIds?: string;
    memberInternshipId?: string;
    captureMode?: InternshipCaptureMode;
  };

  const captureMode: InternshipCaptureMode =
    captureModeParam === 'interventions' ? 'interventions' : 'shifts';

  const shiftIdSet = useMemo(() => {
    const raw = (shiftIdsParam ?? '').trim();
    if (!raw) return new Set<string>();
    return new Set(
      raw
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean)
    );
  }, [shiftIdsParam]);

  const interventionId = useMemo(() => {
    const single = (interventionIdParam ?? '').trim();
    if (single) return single;
    const legacy = (interventionIdsParam ?? '').trim();
    if (!legacy) return '';
    return legacy.split(',')[0]?.trim() ?? '';
  }, [interventionIdParam, interventionIdsParam]);

  const hasMultipleInterventionsInUrl = useMemo(() => {
    if ((interventionIdParam ?? '').trim()) return false;
    const legacy = (interventionIdsParam ?? '').trim();
    if (!legacy) return false;
    return legacy.split(',').map((s) => s.trim()).filter(Boolean).length > 1;
  }, [interventionIdParam, interventionIdsParam]);

  const { data: user, isLoading: userLoading } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
  });

  const isTrainee = user?.permissions?.includes('internship_requests:self') ?? false;

  const { data: activeInternships = [], isLoading: activeInternshipsLoading } = useQuery({
    queryKey: ['my-active-member-internships'],
    queryFn: fetchMyActiveMemberInternships,
    enabled: isTrainee,
  });

  const [memberInternshipId, setMemberInternshipId] = useState('');

  const selectedInternship = useMemo(
    () => activeInternships.find((item) => item.id === memberInternshipId),
    [activeInternships, memberInternshipId]
  );

  const captureModeAllowed = selectedInternship
    ? isCaptureModeAllowedForInternship(
        captureMode,
        selectedInternship.trackStandbyHours,
        selectedInternship.trackIncidents
      )
    : false;

  const hasActiveInternship =
    activeInternships.length > 0 || !!user?.activeMemberInternship;

  const hasSelection =
    captureMode === 'shifts' ? shiftIdSet.size > 0 : !!interventionId;

  const { data: shifts, isLoading: shiftsLoading } = useQuery({
    queryKey: ['my-shifts', 'completed_7d'],
    queryFn: () => fetchMyShifts('completed_7d'),
    enabled: hasActiveInternship && captureMode === 'shifts' && shiftIdSet.size > 0,
  });

  const { data: interventionsData, isLoading: interventionsLoading } = useQuery({
    queryKey: ['trainee-interventions'],
    queryFn: fetchTraineeInterventions,
    enabled: hasActiveInternship && captureMode === 'interventions' && !!interventionId,
  });
  const interventions = interventionsData ?? EMPTY_INTERVENTIONS;

  const { data: templatePointsData, isLoading: pointsLoading } = useQuery({
    queryKey: ['internship-template-points', memberInternshipId],
    queryFn: () => fetchActiveTemplatePoints(memberInternshipId),
    enabled: !!memberInternshipId && hasSelection,
  });
  const templatePoints = templatePointsData ?? EMPTY_TEMPLATE_POINTS;

  const { data: reservedShiftIdsData } = useQuery({
    queryKey: ['internship-reserved-shifts', memberInternshipId],
    queryFn: () => fetchReservedShiftIds(memberInternshipId),
    enabled: !!memberInternshipId && captureMode === 'shifts' && shiftIdSet.size > 0,
  });
  const reservedShiftIds = reservedShiftIdsData ?? EMPTY_STRING_LIST;

  const { data: reservedInterventionIdsData } = useQuery({
    queryKey: ['internship-reserved-interventions', memberInternshipId],
    queryFn: () => fetchReservedInterventionIds(memberInternshipId),
    enabled:
      !!memberInternshipId && captureMode === 'interventions' && !!interventionId,
  });
  const reservedInterventionIds = reservedInterventionIdsData ?? EMPTY_STRING_LIST;

  const reservedShiftIdSet = useMemo(() => new Set(reservedShiftIds), [reservedShiftIds]);
  const reservedInterventionIdSet = useMemo(
    () => new Set(reservedInterventionIds),
    [reservedInterventionIds]
  );

  const activeInternshipIds = useMemo(
    () => activeInternships.map((internship) => internship.id).join(','),
    [activeInternships]
  );

  const selectedShifts = useMemo(
    () => (shifts ?? []).filter((s) => shiftIdSet.has(s.shift.id)),
    [shifts, shiftIdSet]
  );

  const selectedIntervention = useMemo(
    () => interventions.find((item) => item.id === interventionId) ?? null,
    [interventions, interventionId]
  );

  const shiftBlocksPreview = useMemo(() => {
    if (selectedShifts.length === 0) return [];
    const blocks = groupContiguousShiftBlocks(selectedShifts);
    return sortShiftBlocksEarliestFirst(blocks);
  }, [selectedShifts]);

  const selectedShiftsTotalHours = useMemo(
    () => formatTotalShiftHours(selectedShifts),
    [selectedShifts]
  );

  const preceptorShiftIds = useMemo(() => {
    if (captureMode === 'shifts') {
      return [...shiftIdSet].sort();
    }
    return selectedIntervention ? [selectedIntervention.rosterShiftId].sort() : [];
  }, [captureMode, shiftIdSet, selectedIntervention]);

  const selectionResolved =
    captureMode === 'shifts'
      ? !shiftsLoading &&
        shiftIdSet.size > 0 &&
        selectedShifts.length === shiftIdSet.size
      : !interventionsLoading &&
        !!interventionId &&
        !!selectedIntervention;

  const {
    data: preceptorCandidatesData,
    isLoading: candidatesLoading,
    error: candidatesError,
  } = useQuery({
    queryKey: ['internship-preceptor-candidates', preceptorShiftIds.join(',')],
    queryFn: () => fetchInternshipPreceptorCandidates(preceptorShiftIds),
    enabled: !!memberInternshipId && selectionResolved && preceptorShiftIds.length > 0,
  });
  const preceptorCandidates = preceptorCandidatesData ?? EMPTY_PRECEPTOR_CANDIDATES;

  const preceptorCandidateIds = useMemo(
    () => preceptorCandidates.map((candidate) => candidate.userId).join(','),
    [preceptorCandidates]
  );

  const pointsByCategory = useMemo(() => {
    const m = new Map<string, TemplateEvaluationPoint[]>();
    for (const p of templatePoints) {
      const list = m.get(p.categoryName) ?? [];
      list.push(p);
      m.set(p.categoryName, list);
    }
    return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0], 'de'));
  }, [templatePoints]);

  const [preceptorId, setPreceptorId] = useState<string>('');
  const [selectedPoints, setSelectedPoints] = useState<Set<string>>(new Set());

  useEffect(() => {
    if (activeInternshipsLoading || userLoading || !user) return;
    if (!isTrainee || (activeInternships.length === 0 && !user.activeMemberInternship)) {
      navigate({ to: '/' });
    }
  }, [user, userLoading, isTrainee, activeInternships.length, activeInternshipsLoading, navigate]);

  useEffect(() => {
    if (memberInternshipId || activeInternshipsLoading) return;
    const fromSearch = memberInternshipIdParam.trim();
    if (fromSearch && activeInternshipIds.split(',').includes(fromSearch)) {
      setMemberInternshipId(fromSearch);
      return;
    }
    const fromMe = user?.activeMemberInternship?.id;
    if (fromMe && activeInternshipIds.split(',').includes(fromMe)) {
      setMemberInternshipId(fromMe);
    } else if (activeInternships.length === 1) {
      setMemberInternshipId(activeInternships[0].id);
    }
  }, [
    user?.activeMemberInternship?.id,
    activeInternshipIds,
    activeInternships.length,
    activeInternshipsLoading,
    memberInternshipId,
    memberInternshipIdParam,
  ]);

  useEffect(() => {
    setPreceptorId((prev) => (prev === '' ? prev : ''));
    setSelectedPoints((prev) => (prev.size === 0 ? prev : new Set()));
  }, [memberInternshipId]);

  useEffect(() => {
    if (!preceptorCandidateIds) {
      setPreceptorId((prev) => (prev === '' ? prev : ''));
      return;
    }
    const candidateIds = preceptorCandidateIds.split(',');
    setPreceptorId((prev) => (candidateIds.includes(prev) ? prev : candidateIds[0]));
  }, [preceptorCandidateIds]);

  const togglePoint = (p: TemplateEvaluationPoint) => {
    setSelectedPoints((prev) => {
      const next = new Set(prev);
      if (next.has(p.evaluationPointId)) next.delete(p.evaluationPointId);
      else next.add(p.evaluationPointId);
      return next;
    });
  };

  const createMut = useMutation({
    mutationFn: () => {
      if (!selectedInternship || !captureModeAllowed) {
        throw new Error(
          'Die gewählte Erfassungsart passt nicht zu diesem Praktikum. Bitte zurück und erneut wählen.'
        );
      }
      return createInternshipRequest({
        memberInternshipId,
        captureMode,
        shiftIds: captureMode === 'shifts' ? [...shiftIdSet] : [],
        alarmIds: captureMode === 'interventions' && interventionId ? [interventionId] : [],
        preceptorUserId: preceptorId,
        evaluationPointIds: [...selectedPoints],
      });
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['internship-requests'] });
      queryClient.invalidateQueries({ queryKey: ['internship-reserved-shifts'] });
      queryClient.invalidateQueries({ queryKey: ['internship-reserved-interventions'] });
      navigate({ to: '/internship/requests', search: { status: 'pending' } });
    },
  });

  const redirectToNewRef = useRef(false);

  const shouldRedirectToNew = useMemo(() => {
    if (!hasSelection) return true;
    if (hasMultipleInterventionsInUrl) return true;
    if (memberInternshipId && selectedInternship && !captureModeAllowed) return true;
    if (
      captureMode === 'shifts' &&
      !shiftsLoading &&
      shiftIdSet.size > 0 &&
      selectedShifts.length === 0
    ) {
      return true;
    }
    if (
      captureMode === 'interventions' &&
      !interventionsLoading &&
      !!interventionId &&
      !selectedIntervention
    ) {
      return true;
    }
    if (
      captureMode === 'shifts' &&
      reservedShiftIds.length > 0 &&
      shiftIdSet.size > 0 &&
      [...shiftIdSet].some((id) => reservedShiftIdSet.has(id))
    ) {
      return true;
    }
    if (
      captureMode === 'interventions' &&
      reservedInterventionIds.length > 0 &&
      !!interventionId &&
      reservedInterventionIdSet.has(interventionId)
    ) {
      return true;
    }
    return false;
  }, [
    hasSelection,
    hasMultipleInterventionsInUrl,
    memberInternshipId,
    selectedInternship,
    captureModeAllowed,
    captureMode,
    shiftsLoading,
    shiftIdSet,
    selectedShifts.length,
    interventionsLoading,
    interventionId,
    selectedIntervention,
    reservedShiftIds,
    reservedInterventionIds,
    reservedShiftIdSet,
    reservedInterventionIdSet,
  ]);

  useEffect(() => {
    redirectToNewRef.current = false;
  }, [memberInternshipId, captureModeAllowed]);

  useEffect(() => {
    if (!shouldRedirectToNew || redirectToNewRef.current) return;
    redirectToNewRef.current = true;
    navigate({
      to: '/internship/new',
      search: { memberInternshipId: memberInternshipId || undefined },
      replace: true,
    });
  }, [shouldRedirectToNew, memberInternshipId, navigate]);

  const selectionLoading =
    captureMode === 'shifts' ? shiftsLoading : interventionsLoading;

  if (
    userLoading ||
    activeInternshipsLoading ||
    !user ||
    !hasActiveInternship ||
    !hasSelection ||
    selectionLoading ||
    (memberInternshipId && selectedInternship && !captureModeAllowed)
  ) {
    return (
      <Card>
        <CardContent className="flex items-center justify-center gap-2 py-16 text-muted-foreground">
          <Loader2 className="h-5 w-5 animate-spin" />
          <span className="text-sm">Wird geladen…</span>
        </CardContent>
      </Card>
    );
  }

  const canSubmit =
    !!memberInternshipId &&
    captureModeAllowed &&
    !candidatesLoading &&
    !candidatesError &&
    preceptorId &&
    selectedPoints.size > 0;

  return (
    <div className="space-y-8">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="text-lg font-semibold tracking-tight">Anfrage stellen</h2>
        <Button variant="outline" size="sm" asChild>
          <Link
            to="/internship/new"
            search={{ memberInternshipId: memberInternshipId || undefined }}
            className="gap-2"
          >
            <ArrowLeft className="h-4 w-4" />
            Zurück
          </Link>
        </Button>
      </div>

      <Card>
        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-3 space-y-0">
          <CardTitle className="flex items-center gap-2 text-lg">
            {captureMode === 'shifts' ? (
              <Calendar className="h-5 w-5 text-muted-foreground" />
            ) : (
              <Siren className="h-5 w-5 text-muted-foreground" />
            )}
            {captureMode === 'shifts' ? 'Ausgewählte Schichten' : 'Ausgewählter Einsatz'}
          </CardTitle>
          {captureMode === 'shifts' && selectedShifts.length > 0 && (
            <span className="text-sm font-medium tabular-nums text-muted-foreground">
              Gesamt: {selectedShiftsTotalHours}
            </span>
          )}
        </CardHeader>
        <CardContent className="space-y-4">
          {captureMode === 'shifts' &&
            shiftBlocksPreview.map((block, i) => {
              const dayStart = blockCalendarAnchorIso(block);
              const prevDay = i > 0 ? blockCalendarAnchorIso(shiftBlocksPreview[i - 1]) : null;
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
                        i > 0 && 'mt-2 border-t border-border pt-6'
                      )}
                      role="presentation"
                    >
                      {formatShiftDayHeading(dayStart)}
                    </div>
                  )}
                  <ShiftContiguousBlockTable
                    block={block}
                    highlightHandle={user.handle}
                    showContiguousSummary={false}
                  />
                </div>
              );
            })}
          {captureMode === 'interventions' && selectedIntervention && (
            <div className="space-y-2">
              <div
                key={selectedIntervention.id}
                className="rounded-xl border border-border bg-card px-4 py-3.5"
              >
                <div className="font-medium">
                  {selectedIntervention.keyword ??
                    selectedIntervention.description ??
                    selectedIntervention.incidentNumber}
                </div>
                <div className="mt-1 text-sm text-muted-foreground">
                  {formatInterventionDateTime(selectedIntervention.alarmDatetime)}
                  {' · '}
                  {selectedIntervention.targetLocality ??
                    selectedIntervention.targetMunicipality ??
                    selectedIntervention.unitName}
                </div>
                <InterventionShiftMembers
                  members={selectedIntervention.shiftMembers}
                  highlightHandle={user.handle}
                />
              </div>
            </div>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-lg">
            <BookOpen className="h-5 w-5 text-muted-foreground" />
            Praktikum
          </CardTitle>
        </CardHeader>
        <CardContent>
          {activeInternships.length === 0 ? (
            <p className="text-sm text-muted-foreground">Kein aktives Praktikum vorhanden.</p>
          ) : (
            <div>
              <select
                id="member-internship-select"
                aria-label="Praktikum"
                className="flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                value={memberInternshipId}
                onChange={(e) => setMemberInternshipId(e.target.value)}
                required
              >
                {activeInternships.map((internship) => (
                  <option key={internship.id} value={internship.id}>
                    {internship.internshipName}
                  </option>
                ))}
              </select>
            </div>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-lg">
            <UserCircle className="h-5 w-5 text-muted-foreground" />
            Praxisbegleiter
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          {candidatesLoading && (
            <div className="flex items-center gap-2 py-4 text-sm text-muted-foreground">
              <Loader2 className="h-4 w-4 animate-spin" />
              Wird geladen…
            </div>
          )}
          {candidatesError && (
            <div
              className="rounded-lg border border-destructive/40 bg-destructive/5 px-4 py-3 text-sm text-destructive"
              role="alert"
            >
              {(candidatesError as Error).message}
            </div>
          )}
          {!candidatesLoading &&
            !candidatesError &&
            preceptorCandidates.length === 0 && (
              <div
                className="rounded-lg border border-destructive/40 bg-destructive/5 px-4 py-3 text-sm text-destructive"
                role="alert"
              >
                Keine Praxisbegleiter mit der nötigen Berechtigung auf diesen{' '}
                {captureMode === 'shifts' ? 'Schichten' : 'Einsätzen'}. Bitte zurück und andere{' '}
                {captureMode === 'shifts' ? 'Schichten' : 'Einsätze'} wählen oder die Zuweisung
                prüfen lassen.
              </div>
            )}
          <div className="space-y-2" role="radiogroup" aria-label="Praxisbegleiter">
            {!candidatesLoading &&
              !candidatesError &&
              preceptorCandidates.map((c) => (
                <label
                  key={c.userId}
                  className={cn(
                    'flex cursor-pointer items-center gap-3 rounded-xl border px-4 py-3.5 transition-colors',
                    preceptorId === c.userId
                      ? 'border-primary bg-primary/10 shadow-sm ring-1 ring-primary/20'
                      : 'border-border bg-card hover:bg-muted/40'
                  )}
                >
                  <input
                    type="radio"
                    name="preceptor"
                    className="h-4 w-4 shrink-0 accent-primary"
                    checked={preceptorId === c.userId}
                    onChange={() => setPreceptorId(c.userId)}
                  />
                  <span className="min-w-0 flex-1">
                    <span className="font-medium text-foreground">{c.displayName}</span>
                    {c.userHandle ? (
                      <Badge variant="secondary" className="ml-2 align-middle text-xs font-normal">
                        {c.userHandle}
                      </Badge>
                    ) : null}
                  </span>
                </label>
              ))}
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="text-lg">Bewertungspunkte</CardTitle>
          <p className="text-sm text-muted-foreground">
            Wählen Sie mindestens einen Bewertungspunkt für diese Anfrage.
          </p>
        </CardHeader>
        <CardContent>
          {!memberInternshipId && (
            <p className="py-6 text-sm text-muted-foreground">
              Bitte zuerst ein Praktikum auswählen.
            </p>
          )}
          {memberInternshipId && pointsLoading && (
            <div className="flex items-center gap-2 py-8 text-sm text-muted-foreground">
              <Loader2 className="h-4 w-4 animate-spin" />
              Wird geladen…
            </div>
          )}
          {memberInternshipId && !pointsLoading && templatePoints.length === 0 && (
            <p className="py-6 text-sm text-muted-foreground">
              Für dieses Praktikum sind keine Bewertungspunkte hinterlegt.
            </p>
          )}
          {memberInternshipId &&
            !pointsLoading &&
            pointsByCategory.map(([categoryName, points]) => (
              <div key={categoryName} className="mb-6 last:mb-0">
                <p className="mb-3 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                  {categoryName}
                </p>
                <div className="space-y-2">
                  {points.map((p) => {
                    const checked = selectedPoints.has(p.evaluationPointId);
                    return (
                      <label
                        key={p.evaluationPointId}
                        className={cn(
                          'flex cursor-pointer gap-3 rounded-xl border border-border bg-card px-4 py-3.5 transition-colors hover:bg-muted/40',
                          checked && 'border-primary/40 bg-primary/5'
                        )}
                      >
                        <input
                          type="checkbox"
                          className="mt-0.5 h-4 w-4 shrink-0 accent-primary"
                          checked={checked}
                          onChange={() => togglePoint(p)}
                        />
                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="font-medium leading-snug">{p.pointName}</span>
                          </div>
                          {p.pointDescription && (
                            <p className="mt-1 text-sm text-muted-foreground">
                              {p.pointDescription}
                            </p>
                          )}
                        </div>
                      </label>
                    );
                  })}
                </div>
              </div>
            ))}
        </CardContent>
        {createMut.isError && (
          <CardFooter className="flex-col items-stretch border-t border-border pt-6">
            <div className="rounded-lg border border-destructive/50 bg-destructive/5 px-4 py-3 text-sm text-destructive">
              {(createMut.error as Error).message}
            </div>
          </CardFooter>
        )}
      </Card>

      <div className="flex flex-col-reverse gap-3 sm:flex-row sm:justify-end">
        <Button type="button" variant="outline" asChild>
          <Link
            to="/internship/new"
            search={{ memberInternshipId: memberInternshipId || undefined }}
          >
            Abbrechen
          </Link>
        </Button>
        <Button
          type="button"
          disabled={!canSubmit || createMut.isPending}
          onClick={() => createMut.mutate()}
          className="gap-2 sm:min-w-[10rem]"
        >
          {createMut.isPending ? (
            <Loader2 className="h-4 w-4 animate-spin" />
          ) : (
            <Send className="h-4 w-4" />
          )}
          Anfrage senden
        </Button>
      </div>
    </div>
  );
}
