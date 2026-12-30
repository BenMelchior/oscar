import { useMemo, useState, Fragment } from 'react';
import { Link, useParams } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import {
  fetchMemberInternshipEvaluationFeedbacks,
  fetchMemberInternshipEvaluationStats,
  type MemberInternshipEvaluationStatItem,
} from '@/lib/api';
import { EvaluationFeedbackChart } from '@/components/internship/EvaluationFeedbackChart';
import { EvaluationPointProgress } from '@/components/internship/EvaluationPointProgress';
import { MemberInternshipProgressCard } from '@/components/internship/MemberInternshipProgressCard';
import { cn } from '@/lib/utils';
import { BookOpen, ClipboardList, Loader2, PlusCircle, Star } from 'lucide-react';

function internshipStatusLabel(status: string): string {
  switch (status) {
    case 'active':
      return 'Aktiv';
    case 'completed':
      return 'Abgeschlossen';
    default:
      return status;
  }
}

function formatAverageStars(value: number | null): string {
  if (value == null) return '—';
  return new Intl.NumberFormat('de-DE', {
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  }).format(value);
}

function formatDate(iso: string): string {
  return new Intl.DateTimeFormat('de-DE', { dateStyle: 'medium' }).format(new Date(iso));
}

function formatDateTime(iso: string | null): string {
  if (!iso) return '—';
  return new Intl.DateTimeFormat('de-DE', {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(new Date(iso));
}

function StarRating({ stars }: { stars: number }) {
  return (
    <div className="flex gap-0.5" aria-label={`${stars} von 5 Sternen`}>
      {[1, 2, 3, 4, 5].map((n) => (
        <Star
          key={n}
          className={cn(
            'h-4 w-4',
            n <= stars ? 'fill-amber-400 text-amber-400' : 'text-muted-foreground/30'
          )}
        />
      ))}
    </div>
  );
}

export function InternshipMyInternshipDetailPage() {
  const { memberInternshipId } = useParams({ strict: false }) as {
    memberInternshipId: string;
  };

  const [feedbackModalPoint, setFeedbackModalPoint] =
    useState<MemberInternshipEvaluationStatItem | null>(null);

  const { data, isLoading, error } = useQuery({
    queryKey: ['member-internship-evaluation-stats', memberInternshipId],
    queryFn: () => fetchMemberInternshipEvaluationStats(memberInternshipId),
    enabled: !!memberInternshipId,
  });

  const {
    data: feedbacks = [],
    isLoading: feedbacksLoading,
    error: feedbacksError,
  } = useQuery({
    queryKey: [
      'member-internship-evaluation-feedbacks',
      memberInternshipId,
      feedbackModalPoint?.evaluationPointId,
    ],
    queryFn: () =>
      fetchMemberInternshipEvaluationFeedbacks(
        memberInternshipId,
        feedbackModalPoint!.evaluationPointId
      ),
    enabled: !!memberInternshipId && !!feedbackModalPoint,
  });

  const pointsByCategory = useMemo(() => {
    if (!data) return [];
    const map = new Map<string, typeof data.points>();
    for (const point of data.points) {
      const list = map.get(point.categoryName) ?? [];
      list.push(point);
      map.set(point.categoryName, list);
    }
    return [...map.entries()].sort((a, b) => a[0].localeCompare(b[0], 'de'));
  }, [data]);

  if (!memberInternshipId) {
    return <p className="text-sm text-muted-foreground">Ungültiges Praktikum.</p>;
  }

  if (isLoading) {
    return (
      <div className="flex items-center justify-center gap-2 py-16 text-muted-foreground">
        <Loader2 className="h-5 w-5 animate-spin" />
        Wird geladen…
      </div>
    );
  }

  if (error || !data) {
    return (
      <Card className="border-destructive/50">
        <CardContent className="py-6 text-sm text-destructive">
          {(error as Error)?.message ?? 'Nicht gefunden'}
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="space-y-8">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h2 className="text-lg font-semibold tracking-tight">{data.internshipName}</h2>
          <p className="mt-1 text-sm text-muted-foreground">
            Gestartet am {formatDate(data.startedAt)}
            {data.completedAt ? ` · Abgeschlossen am ${formatDate(data.completedAt)}` : ''}
          </p>
        </div>
        <Badge variant={data.status === 'active' ? 'outline' : 'secondary'}>
          {internshipStatusLabel(data.status)}
        </Badge>
      </div>

      <MemberInternshipProgressCard
        points={data.points}
        completedStandbyHours={data.completedStandbyHours}
        requiredStandbyHours={data.requiredStandbyHours}
        completedIncidents={data.completedIncidents}
        requiredIncidents={data.requiredIncidents}
      />

      <div className="flex flex-wrap gap-3">
        <Button asChild className="gap-2">
          <Link
            to="/internship/new"
            search={{ memberInternshipId }}
          >
            <PlusCircle className="h-4 w-4" />
            Neue Anfrage stellen
          </Link>
        </Button>
        <Button variant="outline" asChild className="gap-2">
          <Link
            to="/internship/requests"
            search={{ memberInternshipId }}
          >
            <ClipboardList className="h-4 w-4" />
            Anfragen anzeigen
          </Link>
        </Button>
      </div>

      <Card>
        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-3 space-y-0">
          <CardTitle className="flex items-center gap-2 text-lg">
            <BookOpen className="h-5 w-5 text-muted-foreground" />
            Bewertungspunkte
          </CardTitle>
        </CardHeader>
        <CardContent>
          {pointsByCategory.length === 0 ? (
            <p className="py-6 text-sm text-muted-foreground">
              Für dieses Praktikum sind keine Bewertungspunkte hinterlegt.
            </p>
          ) : (
            <div className="overflow-x-auto rounded-xl border border-border">
              <table className="w-full min-w-[36rem] table-fixed border-collapse text-sm">
                <thead>
                  <tr className="border-b border-border bg-muted/40">
                    <th className="px-4 py-3 text-left text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                      Bewertungspunkt
                    </th>
                    <th className="w-32 px-4 py-3 text-center text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                      Bewertungen
                    </th>
                    <th className="w-36 px-4 py-3 text-center text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                      Fortschritt
                    </th>
                    <th className="w-28 px-4 py-3 text-center text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                      Durchschnitt
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {pointsByCategory.map(([categoryName, points]) => (
                    <Fragment key={categoryName}>
                      <tr className="border-b border-border bg-muted/20">
                        <td
                          colSpan={4}
                          className="px-4 py-2 text-xs font-semibold uppercase tracking-wide text-muted-foreground"
                        >
                          {categoryName}
                        </td>
                      </tr>
                      {points.map((point) => (
                        <tr
                          key={point.evaluationPointId}
                          className="border-b border-border/70 last:border-b-0"
                        >
                          <td className="px-4 py-3 align-middle">
                            <div className="font-medium leading-snug">{point.pointName}</div>
                            {point.pointDescription && (
                              <p className="mt-0.5 truncate text-xs text-muted-foreground">
                                {point.pointDescription}
                              </p>
                            )}
                          </td>
                          <td className="px-4 py-3 align-middle text-center">
                            <div className="inline-flex items-center justify-center gap-2">
                              <span className="tabular-nums">{point.feedbackCount}</span>
                              {point.feedbackCount > 1 && (
                                <Button
                                  type="button"
                                  variant="ghost"
                                  size="sm"
                                  className="h-7 px-2 text-xs"
                                  onClick={() => setFeedbackModalPoint(point)}
                                >
                                  Alle
                                </Button>
                              )}
                            </div>
                          </td>
                          <td className="px-4 py-3 align-middle">
                            <EvaluationPointProgress point={point} variant="compact" />
                          </td>
                          <td className="px-4 py-3 align-middle text-center">
                            <span
                              className={cn(
                                'inline-flex items-center justify-center gap-1 tabular-nums',
                                point.averageStars == null && 'text-muted-foreground'
                              )}
                            >
                              {point.averageStars != null && (
                                <Star className="h-3.5 w-3.5 fill-amber-400 text-amber-400" />
                              )}
                              {formatAverageStars(point.averageStars)}
                            </span>
                          </td>
                        </tr>
                      ))}
                    </Fragment>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </CardContent>
      </Card>

      <Dialog
        open={!!feedbackModalPoint}
        onOpenChange={(open) => {
          if (!open) setFeedbackModalPoint(null);
        }}
      >
        <DialogContent className="flex max-h-[85vh] w-full max-w-4xl flex-col gap-0 overflow-hidden p-0 sm:max-w-4xl">
          <DialogHeader className="shrink-0 space-y-1 border-b border-border px-6 py-5 pr-14">
            <DialogTitle>{feedbackModalPoint?.pointName ?? 'Bewertungen'}</DialogTitle>
            {feedbackModalPoint && (
              <p className="text-sm text-muted-foreground">
                {feedbackModalPoint.feedbackCount} Bewertungen
              </p>
            )}
          </DialogHeader>

          {!feedbacksLoading && !feedbacksError && feedbacks.length > 0 && (
            <div className="shrink-0 border-b border-border px-6 py-4">
              <EvaluationFeedbackChart feedbacks={feedbacks} />
            </div>
          )}

          <div className="min-h-0 flex-1 overflow-y-auto px-6 py-4">
            {feedbacksLoading && (
              <div className="flex items-center justify-center gap-2 py-12 text-muted-foreground">
                <Loader2 className="h-5 w-5 animate-spin" />
                Wird geladen…
              </div>
            )}

            {feedbacksError && (
              <p className="py-4 text-sm text-destructive">
                {(feedbacksError as Error).message}
              </p>
            )}

            {!feedbacksLoading && !feedbacksError && feedbacks.length === 0 && (
              <p className="py-4 text-sm text-muted-foreground">Keine Bewertungen vorhanden.</p>
            )}

            {!feedbacksLoading && !feedbacksError && feedbacks.length > 0 && (
              <div className="overflow-x-auto rounded-xl border border-border">
                <table className="w-full min-w-[40rem] border-collapse text-sm">
                  <thead>
                    <tr className="border-b border-border bg-muted/40">
                      <th className="w-44 px-4 py-2.5 text-left text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                        Praxisbegleiter
                      </th>
                      <th className="w-36 px-4 py-2.5 text-left text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                        Datum
                      </th>
                      <th className="w-32 px-4 py-2.5 text-center text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                        Sterne
                      </th>
                      <th className="px-4 py-2.5 text-left text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                        Kommentar
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {feedbacks.map((feedback) => (
                      <tr
                        key={feedback.requestId}
                        className="border-b border-border/70 align-top last:border-b-0"
                      >
                        <td className="px-4 py-3">
                          <p className="font-medium">{feedback.preceptorDisplayName}</p>
                          <p className="text-xs text-muted-foreground">{feedback.preceptorHandle}</p>
                        </td>
                        <td className="px-4 py-3 text-muted-foreground tabular-nums">
                          {formatDateTime(feedback.completedAt)}
                        </td>
                        <td className="px-4 py-3">
                          <div className="flex justify-center">
                            <StarRating stars={feedback.stars} />
                          </div>
                        </td>
                        <td className="px-4 py-3 text-foreground">
                          {feedback.comment?.trim() ? feedback.comment : (
                            <span className="text-muted-foreground">Kein Kommentar</span>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
