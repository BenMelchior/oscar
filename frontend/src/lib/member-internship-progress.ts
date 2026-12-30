import type { MemberInternshipEvaluationStatItem } from '@/lib/api';

export function computeRequiredPointProgress(points: MemberInternshipEvaluationStatItem[]) {
  const requiredPoints = points.filter((point) => point.isRequired);

  let completedEvaluations = 0;
  let requiredEvaluations = 0;

  for (const point of requiredPoints) {
    const requiredCount = point.requiredEvaluationCount ?? 1;
    requiredEvaluations += requiredCount;
    completedEvaluations += Math.min(point.feedbackCount, requiredCount);
  }

  return {
    completedCount: completedEvaluations,
    totalCount: requiredEvaluations,
    percent:
      requiredEvaluations === 0
        ? null
        : Math.min(
            100,
            Math.round((completedEvaluations / requiredEvaluations) * 100)
          ),
  };
}

export function computePointEvaluationProgress(
  point: MemberInternshipEvaluationStatItem
): number | null {
  if (!point.isRequired) {
    return null;
  }

  const requiredCount = point.requiredEvaluationCount ?? 1;
  if (requiredCount <= 0) {
    return null;
  }

  return Math.min(100, Math.round((point.feedbackCount / requiredCount) * 100));
}

export function computeStandbyHoursProgress(
  completedStandbyHours: number,
  requiredStandbyHours: number | null | undefined
) {
  if (requiredStandbyHours == null || requiredStandbyHours <= 0) {
    return null;
  }

  return {
    completedCount: completedStandbyHours,
    totalCount: requiredStandbyHours,
    percent: Math.min(
      100,
      Math.round((completedStandbyHours / requiredStandbyHours) * 100)
    ),
  };
}

export function computeIncidentsProgress(
  completedIncidents: number,
  requiredIncidents: number | null | undefined
) {
  if (requiredIncidents == null || requiredIncidents <= 0) {
    return null;
  }

  return {
    completedCount: completedIncidents,
    totalCount: requiredIncidents,
    percent: Math.min(
      100,
      Math.round((completedIncidents / requiredIncidents) * 100)
    ),
  };
}

export function computeTotalProgress(
  pointsProgress: ReturnType<typeof computeRequiredPointProgress> | null,
  hoursProgress: ReturnType<typeof computeStandbyHoursProgress> | null,
  incidentsProgress: ReturnType<typeof computeIncidentsProgress> | null = null
): number | null {
  const percents: number[] = [];

  if (pointsProgress?.percent != null) {
    percents.push(pointsProgress.percent);
  }
  if (hoursProgress?.percent != null) {
    percents.push(hoursProgress.percent);
  }
  if (incidentsProgress?.percent != null) {
    percents.push(incidentsProgress.percent);
  }

  if (percents.length === 0) {
    return null;
  }

  return Math.round(percents.reduce((sum, value) => sum + value, 0) / percents.length);
}

export function totalProgressDetail(
  pointsProgress: ReturnType<typeof computeRequiredPointProgress> | null,
  hoursProgress: ReturnType<typeof computeStandbyHoursProgress> | null,
  incidentsProgress: ReturnType<typeof computeIncidentsProgress> | null = null
): string {
  const hasPoints = pointsProgress?.percent != null;
  const hasHours = hoursProgress?.percent != null;
  const hasIncidents = incidentsProgress?.percent != null;

  const parts: string[] = [];
  if (hasPoints) parts.push('Pflichtpunkten');
  if (hasHours) parts.push('Bereitschaftsstunden');
  if (hasIncidents) parts.push('Einsätzen');

  if (parts.length === 0) return '';
  if (parts.length === 1) {
    return `Basierend auf ${parts[0]}`;
  }
  return `Durchschnitt aus ${parts.join(', ')}`;
}

export function formatPercent(value: number): string {
  return new Intl.NumberFormat('de-DE', {
    maximumFractionDigits: 0,
  }).format(value);
}

export function formatHoursCount(hours: number): string {
  return new Intl.NumberFormat('de-DE', {
    maximumFractionDigits: 0,
  }).format(hours);
}
