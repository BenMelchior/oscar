import { useMemo } from 'react';
import { Card, CardContent } from '@/components/ui/card';
import type { MemberInternshipEvaluationStatItem } from '@/lib/api';
import {
  computeIncidentsProgress,
  computeRequiredPointProgress,
  computeStandbyHoursProgress,
  computeTotalProgress,
  formatHoursCount,
  formatPercent,
  totalProgressDetail,
} from '@/lib/member-internship-progress';
import { cn } from '@/lib/utils';

function ProgressSection({
  label,
  detail,
  percent,
  progressLabel,
  emphasized = false,
}: {
  label: string;
  detail: string;
  percent: number | null;
  progressLabel: string;
  emphasized?: boolean;
}) {
  return (
    <div>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
            {label}
          </p>
          <p className="mt-1 text-sm text-foreground">{detail}</p>
        </div>
        {percent != null && (
          <p
            className={cn(
              'font-semibold tabular-nums tracking-tight',
              emphasized ? 'text-3xl' : 'text-2xl'
            )}
          >
            {formatPercent(percent)} %
          </p>
        )}
      </div>

      {percent != null && (
        <div
          className={cn(
            'mt-3 w-full overflow-hidden rounded-full bg-muted',
            emphasized ? 'h-3' : 'h-2'
          )}
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={percent}
          aria-label={progressLabel}
        >
          <div
            className="h-full rounded-full bg-primary transition-all"
            style={{ width: `${percent}%` }}
          />
        </div>
      )}
    </div>
  );
}

export function MemberInternshipProgressCard({
  points,
  completedStandbyHours,
  requiredStandbyHours,
  completedIncidents,
  requiredIncidents,
}: {
  points: MemberInternshipEvaluationStatItem[];
  completedStandbyHours: number;
  requiredStandbyHours: number | null;
  completedIncidents?: number;
  requiredIncidents?: number | null;
}) {
  const requiredProgress = useMemo(() => computeRequiredPointProgress(points), [points]);
  const standbyHoursProgress = useMemo(
    () => computeStandbyHoursProgress(completedStandbyHours, requiredStandbyHours),
    [completedStandbyHours, requiredStandbyHours]
  );
  const incidentsProgress = useMemo(
    () => computeIncidentsProgress(completedIncidents ?? 0, requiredIncidents),
    [completedIncidents, requiredIncidents]
  );
  const totalProgress = useMemo(
    () => computeTotalProgress(requiredProgress, standbyHoursProgress, incidentsProgress),
    [requiredProgress, standbyHoursProgress, incidentsProgress]
  );

  if (!requiredProgress && !standbyHoursProgress && !incidentsProgress) {
    return null;
  }

  return (
    <Card>
      <CardContent className="space-y-5 py-4">
        {totalProgress != null && (
          <>
            <ProgressSection
              label="Gesamt"
              detail={totalProgressDetail(requiredProgress, standbyHoursProgress, incidentsProgress)}
              percent={totalProgress}
              progressLabel="Gesamtfortschritt des Praktikums"
              emphasized
            />
            <div className="border-b border-border" />
          </>
        )}

        <ProgressSection
          label="Pflichtpunkte"
          detail={
            requiredProgress.totalCount === 0
              ? 'Keine Pflichtpunkte definiert'
              : `${requiredProgress.completedCount} von ${requiredProgress.totalCount} erforderlichen Bewertungen erfüllt`
          }
          percent={requiredProgress.percent}
          progressLabel="Fortschritt der Pflichtpunkte"
        />

        {standbyHoursProgress && (
          <ProgressSection
            label="Bereitschaftsstunden"
            detail={`${formatHoursCount(standbyHoursProgress.completedCount)} von ${formatHoursCount(standbyHoursProgress.totalCount)} Bereitschaftsstunden absolviert`}
            percent={standbyHoursProgress.percent}
            progressLabel="Fortschritt der Bereitschaftsstunden"
          />
        )}

        {incidentsProgress && (
          <ProgressSection
            label="Einsätze"
            detail={`${incidentsProgress.completedCount} von ${incidentsProgress.totalCount} Einsätzen absolviert`}
            percent={incidentsProgress.percent}
            progressLabel="Fortschritt der Einsätze"
          />
        )}
      </CardContent>
    </Card>
  );
}
