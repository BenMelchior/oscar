import { useMemo, useState } from 'react';
import { Link, useNavigate, useParams } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ShiftContiguousBlockTable } from '@/components/ShiftContiguousBlockTable';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { fetchMe } from '@/lib/auth';
import {
  INTERNSHIP_PRECEPTOR_PERMISSION,
  INTERNSHIP_REQUESTS_READ_ALL_PERMISSION,
} from '@/lib/route-guards';
import {
  completeInternshipRequest,
  fetchInternshipRequestDetail,
  rejectInternshipRequest,
} from '@/lib/api';
import {
  blockCalendarAnchorIso,
  formatTotalHoursFromShiftRanges,
  groupContiguousShiftBlocks,
  sameLocalCalendarDay,
  formatShiftDayHeading,
} from '@/lib/shift-blocks';
import { cn } from '@/lib/utils';
import {
  ArrowLeft,
  BookOpen,
  Calendar,
  ClipboardList,
  List,
  Loader2,
  Star,
  UserCircle,
} from 'lucide-react';

function requestStatusLabel(status: string): string {
  switch (status) {
    case 'pending':
      return 'Offen';
    case 'completed':
      return 'Genehmigt';
    case 'rejected':
      return 'Abgelehnt';
    default:
      return status;
  }
}

function requestStatusBadgeVariant(
  status: string
): 'success' | 'warning' | 'destructive' | 'outline' {
  switch (status) {
    case 'completed':
      return 'success';
    case 'rejected':
      return 'destructive';
    case 'pending':
      return 'warning';
    default:
      return 'outline';
  }
}

function formatDateTime(iso: string): string {
  return new Intl.DateTimeFormat('de-DE', {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(new Date(iso));
}

function StarRatingInput({
  value,
  onChange,
}: {
  value: number;
  onChange: (stars: number) => void;
}) {
  const [hover, setHover] = useState(0);
  const display = hover || value;

  return (
    <div
      className="flex gap-1"
      role="radiogroup"
      aria-label="Bewertung von 1 bis 5 Sternen"
      onMouseLeave={() => setHover(0)}
    >
      {[1, 2, 3, 4, 5].map((n) => (
        <button
          key={n}
          type="button"
          role="radio"
          aria-checked={value === n}
          aria-label={`${n} ${n === 1 ? 'Stern' : 'Sterne'}`}
          className="rounded p-0.5 transition-transform hover:scale-110 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          onMouseEnter={() => setHover(n)}
          onClick={() => onChange(n)}
        >
          <Star
            className={cn(
              'h-6 w-6',
              n <= display ? 'fill-amber-400 text-amber-400' : 'text-muted-foreground/30'
            )}
          />
        </button>
      ))}
    </div>
  );
}

export function InternshipRequestDetailPage() {
  const params = useParams({ strict: false }) as { requestId?: string };
  const requestId = params.requestId ?? '';
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const { data: user } = useQuery({ queryKey: ['me'], queryFn: fetchMe });

  const { data: detail, isLoading, error } = useQuery({
    queryKey: ['internship-request', requestId],
    queryFn: () => fetchInternshipRequestDetail(requestId),
    enabled: !!requestId,
  });

  const [starsByPoint, setStarsByPoint] = useState<Record<string, number>>({});
  const [commentByPoint, setCommentByPoint] = useState<Record<string, string>>({});
  const [rejectReason, setRejectReason] = useState('');

  const isPreceptor = user && detail && user.id === detail.preceptorUserId;
  const isTrainee = user && detail && user.id === detail.traineeUserId;
  const canViewAll =
    user?.permissions?.includes(INTERNSHIP_REQUESTS_READ_ALL_PERMISSION) ??
    false;
  const canViewAsPreceptorRole =
    user?.permissions?.includes(INTERNSHIP_PRECEPTOR_PERMISSION) ?? false;
  const isTraining = detail?.captureMode === 'training';
  const isPending = detail?.status === 'pending';

  const shiftsTotalHours = useMemo(
    () =>
      detail
        ? formatTotalHoursFromShiftRanges(
            detail.shifts.map((item) => ({
              startAt: item.shift.startAt,
              endAt: item.shift.endAt,
            }))
          )
        : '',
    [detail]
  );

  const shiftHighlightHandles = useMemo(() => {
    if (!detail || !user) {
      return { primary: null as string | null, secondary: null as string | null };
    }
    if (user.id === detail.preceptorUserId) {
      return {
        primary: detail.preceptorHandle,
        secondary: detail.traineeHandle,
      };
    }
    if (user.id === detail.traineeUserId) {
      return {
        primary: detail.traineeHandle,
        secondary: detail.preceptorHandle,
      };
    }
    return { primary: null, secondary: null };
  }, [detail, user]);

  const shiftBlocks = useMemo(
    () => (detail?.shifts.length ? groupContiguousShiftBlocks(detail.shifts) : []),
    [detail?.shifts]
  );

  const pointsByCategory = useMemo(() => {
    if (!detail) return [];
    const map = new Map<string, typeof detail.points>();
    for (const point of detail.points) {
      const list = map.get(point.categoryName) ?? [];
      list.push(point);
      map.set(point.categoryName, list);
    }
    return [...map.entries()].sort((a, b) => a[0].localeCompare(b[0], 'de'));
  }, [detail]);

  const allRated = useMemo(() => {
    if (!detail?.points.length) return false;
    return detail.points.every((p) => (starsByPoint[p.evaluationPointId] ?? 0) >= 1);
  }, [detail?.points, starsByPoint]);

  const completeMut = useMutation({
    mutationFn: () => {
      if (!detail) throw new Error('Missing detail');
      return completeInternshipRequest(
        requestId,
        detail.points.map((p) => ({
          evaluationPointId: p.evaluationPointId,
          stars: starsByPoint[p.evaluationPointId]!,
          comment: commentByPoint[p.evaluationPointId]?.trim() || null,
        }))
      );
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['internship-request', requestId] });
      queryClient.invalidateQueries({ queryKey: ['internship-requests'] });
      navigate({ to: '/internship/requests', search: { status: 'completed' } });
    },
  });

  const rejectMut = useMutation({
    mutationFn: () =>
      rejectInternshipRequest(requestId, rejectReason.trim() || undefined),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['internship-request', requestId] });
      queryClient.invalidateQueries({ queryKey: ['internship-requests'] });
      queryClient.invalidateQueries({ queryKey: ['internship-reserved-shifts'] });
      navigate({ to: '/internship/requests', search: { status: 'pending' } });
    },
  });

  if (!requestId) {
    return <p className="text-sm text-muted-foreground">Ungültige Anfrage.</p>;
  }

  if (isLoading) {
    return (
      <div className="flex items-center justify-center gap-2 py-16 text-muted-foreground">
        <Loader2 className="h-5 w-5 animate-spin" />
        Wird geladen…
      </div>
    );
  }

  if (error || !detail) {
    return (
      <Card className="border-destructive/50">
        <CardContent className="py-6 text-sm text-destructive">
          {(error as Error)?.message ?? 'Nicht gefunden'}
        </CardContent>
      </Card>
    );
  }

  if (!isPreceptor && !isTrainee && !canViewAll && !canViewAsPreceptorRole) {
    return (
      <Card>
        <CardContent className="py-6 text-sm text-muted-foreground">
          Sie gehören nicht zu dieser Anfrage.
        </CardContent>
      </Card>
    );
  }

  const backTo = isTrainee
    ? detail.status === 'completed'
      ? { to: '/internship/requests' as const, search: { status: 'completed' as const } }
      : detail.status === 'rejected'
        ? { to: '/internship/requests' as const, search: { status: 'rejected' as const } }
        : { to: '/internship/requests' as const, search: { status: 'pending' as const } }
    : { to: '/' as const, search: undefined };

  return (
    <div className="space-y-8">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold tracking-tight">Praktikumsanfrage</h2>
          <p className="mt-1 text-sm text-muted-foreground">
            {detail.internshipName} · {formatDateTime(detail.createdAt)}
          </p>
        </div>
        <Button variant="outline" size="sm" asChild>
          <Link to={backTo.to} search={backTo.search} className="gap-2">
            <ArrowLeft className="h-4 w-4" />
            Zurück
          </Link>
        </Button>
      </div>

      <Card>
        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-3 space-y-0">
          <CardTitle className="flex items-center gap-2 text-lg">
            <ClipboardList className="h-5 w-5 text-muted-foreground" />
            Details
          </CardTitle>
          <Badge variant={requestStatusBadgeVariant(detail.status)}>
            {requestStatusLabel(detail.status)}
          </Badge>
          {isTraining && <Badge variant="secondary">Training</Badge>}
        </CardHeader>
        <CardContent className="grid gap-4 sm:grid-cols-2">
          <div className="space-y-1 text-sm">
            <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              Praktikant
            </p>
            <p className="font-medium">{detail.traineeDisplayName}</p>
            <p className="text-muted-foreground">{detail.traineeHandle}</p>
          </div>
          <div className="space-y-1 text-sm">
            <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              Praxisbegleiter
            </p>
            <p className="font-medium">{detail.preceptorDisplayName}</p>
            <p className="text-muted-foreground">{detail.preceptorHandle}</p>
          </div>
          {detail.completedAt && (
            <div className="space-y-1 text-sm sm:col-span-2">
              <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                Abgeschlossen am
              </p>
              <p>{formatDateTime(detail.completedAt)}</p>
            </div>
          )}
        </CardContent>
      </Card>

      {!isTraining && (
      <>
      <Card>
        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-3 space-y-0">
          <CardTitle className="flex items-center gap-2 text-lg">
            <Calendar className="h-5 w-5 text-muted-foreground" />
            Schichten
          </CardTitle>
          {detail.shifts.length > 0 && (
            <span className="text-sm font-medium tabular-nums text-muted-foreground">
              Gesamt: {shiftsTotalHours}
            </span>
          )}
        </CardHeader>
        <CardContent className="space-y-4">
          {detail.shifts.length === 0 ? (
            <p className="text-sm text-muted-foreground">Keine Schichten hinterlegt.</p>
          ) : (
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
                        i > 0 && 'mt-2 border-t border-border pt-6'
                      )}
                      role="presentation"
                    >
                      {formatShiftDayHeading(dayStart)}
                    </div>
                  )}
                  <ShiftContiguousBlockTable
                    block={block}
                    highlightHandle={shiftHighlightHandles.primary}
                    secondaryHighlightHandle={shiftHighlightHandles.secondary}
                  />
                </div>
              );
            })
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-lg">
            <List className="h-5 w-5 text-muted-foreground" />
            Einsätze
          </CardTitle>
        </CardHeader>
        <CardContent>
          {detail.interventions.length === 0 ? (
            <p className="text-sm text-muted-foreground">
              Keine Einsätze im ausgewählten Schichtzeitraum.
            </p>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full min-w-[640px] text-sm">
                <thead>
                  <tr className="border-b border-border bg-muted/40">
                    <th className="px-4 py-3 text-left font-medium">Uhrzeit</th>
                    <th className="px-4 py-3 text-left font-medium">Stichwort</th>
                    <th className="px-4 py-3 text-left font-medium">Ortschaft</th>
                    <th className="px-4 py-3 text-left font-medium">Einsatzmittel</th>
                  </tr>
                </thead>
                <tbody>
                  {detail.interventions.map((intervention) => {
                    const alarmDate = intervention.alarmDatetime
                      ? new Date(intervention.alarmDatetime)
                      : null;
                    const time = alarmDate
                      ? new Intl.DateTimeFormat('de-DE', {
                          dateStyle: 'short',
                          timeStyle: 'short',
                        }).format(alarmDate)
                      : '—';
                    return (
                      <tr
                        key={`${intervention.rosterShiftId}-${intervention.id}`}
                        className="border-b border-border last:border-0"
                      >
                        <td className="px-4 py-3.5 tabular-nums">{time}</td>
                        <td className="px-4 py-3.5">
                          {intervention.keyword ?? intervention.description ?? '—'}
                        </td>
                        <td className="px-4 py-3.5">
                          {intervention.targetLocality ??
                            intervention.targetMunicipality ??
                            '—'}
                        </td>
                        <td className="px-4 py-3.5">
                          {intervention.resourceCalled ?? intervention.unitName}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </CardContent>
      </Card>
      </>
      )}

      {!(isPreceptor && isPending) && (
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-lg">
              <BookOpen className="h-5 w-5 text-muted-foreground" />
              Bewertungspunkte
            </CardTitle>
          </CardHeader>
          <CardContent>
            {pointsByCategory.length === 0 ? (
              <p className="text-sm text-muted-foreground">Keine Bewertungspunkte ausgewählt.</p>
            ) : (
              pointsByCategory.map(([categoryName, points]) => (
                <div key={categoryName} className="mb-6 last:mb-0">
                  <p className="mb-3 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                    {categoryName}
                  </p>
                  <div className="space-y-2">
                    {points.map((point) => (
                      <div
                        key={point.evaluationPointId}
                        className="rounded-xl border border-border bg-card px-4 py-3.5"
                      >
                        <span className="font-medium leading-snug">{point.pointName}</span>
                      </div>
                    ))}
                  </div>
                </div>
              ))
            )}
          </CardContent>
        </Card>
      )}

      {detail.status === 'completed' && detail.evaluations.length > 0 && (
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-lg">
              <Star className="h-5 w-5 text-muted-foreground" />
              Bewertungen
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            {pointsByCategory.map(([categoryName, points]) => (
              <div key={categoryName} className="space-y-3">
                <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                  {categoryName}
                </p>
                {points.map((point) => {
                  const evaluation = detail.evaluations.find(
                    (entry) => entry.evaluationPointId === point.evaluationPointId
                  );
                  return (
                    <div
                      key={point.evaluationPointId}
                      className="rounded-xl border border-border bg-card px-4 py-3.5"
                    >
                      <div className="font-medium">{point.pointName}</div>
                      {evaluation && (
                        <div className="mt-3 space-y-2">
                          <div className="flex gap-1">
                            {[1, 2, 3, 4, 5].map((n) => (
                              <Star
                                key={n}
                                className={cn(
                                  'h-5 w-5',
                                  n <= evaluation.stars
                                    ? 'fill-amber-400 text-amber-400'
                                    : 'text-muted-foreground/30'
                                )}
                              />
                            ))}
                          </div>
                          {evaluation.comment && (
                            <p className="text-sm text-muted-foreground">{evaluation.comment}</p>
                          )}
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            ))}
          </CardContent>
        </Card>
      )}

      {detail.status === 'rejected' && detail.rejectionReason && (
        <Card className="border-destructive/40">
          <CardContent className="py-4 text-sm">
            <span className="font-medium text-destructive">Abgelehnt:</span>{' '}
            {detail.rejectionReason}
          </CardContent>
        </Card>
      )}

      {isTrainee && isPending && (
        <Card className="border-dashed">
          <CardContent className="flex items-center gap-3 py-6 text-sm text-muted-foreground">
            <UserCircle className="h-5 w-5 shrink-0" />
            Warten auf die Bewertung durch den Praxisbegleiter.
          </CardContent>
        </Card>
      )}

      {isPreceptor && isPending && (
        <>
          <Card>
            <CardHeader>
              <CardTitle className="text-lg">Bewertung abgeben</CardTitle>
              <p className="text-sm text-muted-foreground">
                Bewerten Sie jeden Punkt mit 1 bis 5 Sternen.
              </p>
            </CardHeader>
            <CardContent className="space-y-6">
              {pointsByCategory.map(([categoryName, points]) => (
                <div key={categoryName} className="space-y-3">
                  <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                    {categoryName}
                  </p>
                  {points.map((point) => (
                    <div
                      key={point.evaluationPointId}
                      className="rounded-xl border border-border bg-card px-4 py-3.5"
                    >
                      <div className="font-medium">{point.pointName}</div>
                      <div className="mt-3">
                        <Label className="text-xs text-muted-foreground">Bewertung</Label>
                        <div className="mt-1">
                          <StarRatingInput
                            value={starsByPoint[point.evaluationPointId] ?? 0}
                            onChange={(stars) =>
                              setStarsByPoint((prev) => ({
                                ...prev,
                                [point.evaluationPointId]: stars,
                              }))
                            }
                          />
                        </div>
                      </div>
                      <div className="mt-3">
                        <Label
                          htmlFor={`c-${point.evaluationPointId}`}
                          className="text-xs text-muted-foreground"
                        >
                          Kommentar (optional)
                        </Label>
                        <Input
                          id={`c-${point.evaluationPointId}`}
                          className="mt-1"
                          value={commentByPoint[point.evaluationPointId] ?? ''}
                          onChange={(e) =>
                            setCommentByPoint((prev) => ({
                              ...prev,
                              [point.evaluationPointId]: e.target.value,
                            }))
                          }
                        />
                      </div>
                    </div>
                  ))}
                </div>
              ))}
            </CardContent>
            {(completeMut.isError || rejectMut.isError) && (
              <CardFooter className="flex-col items-stretch border-t border-border pt-6">
                {completeMut.isError && (
                  <div className="rounded-lg border border-destructive/50 bg-destructive/5 px-4 py-3 text-sm text-destructive">
                    {(completeMut.error as Error).message}
                  </div>
                )}
                {rejectMut.isError && (
                  <div className="rounded-lg border border-destructive/50 bg-destructive/5 px-4 py-3 text-sm text-destructive">
                    {(rejectMut.error as Error).message}
                  </div>
                )}
              </CardFooter>
            )}
          </Card>

          <Card className="border-dashed">
            <CardHeader>
              <CardTitle className="text-base">Anfrage ablehnen</CardTitle>
            </CardHeader>
            <CardContent className="space-y-3">
              <Input
                placeholder="Grund (optional)"
                value={rejectReason}
                onChange={(e) => setRejectReason(e.target.value)}
              />
              <Button
                type="button"
                variant="destructive"
                disabled={rejectMut.isPending}
                onClick={() => rejectMut.mutate()}
              >
                {rejectMut.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                Ablehnen
              </Button>
            </CardContent>
          </Card>

          <div className="flex flex-col-reverse gap-3 sm:flex-row sm:justify-end">
            <Button
              type="button"
              disabled={!allRated || completeMut.isPending}
              onClick={() => completeMut.mutate()}
              className="gap-2 sm:min-w-[10rem]"
            >
              {completeMut.isPending ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : (
                <Star className="h-4 w-4" />
              )}
              Annehmen und Speichern
            </Button>
          </div>
        </>
      )}
    </div>
  );
}
