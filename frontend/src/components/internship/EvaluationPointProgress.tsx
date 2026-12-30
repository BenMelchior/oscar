import type { MemberInternshipEvaluationStatItem } from '@/lib/api';
import {
  computePointEvaluationProgress,
  formatPercent,
} from '@/lib/member-internship-progress';

type EvaluationPointProgressProps = {
  point: MemberInternshipEvaluationStatItem;
  className?: string;
  variant?: 'default' | 'compact';
};

export function EvaluationPointProgress({
  point,
  className,
  variant = 'default',
}: EvaluationPointProgressProps) {
  const percent = computePointEvaluationProgress(point);

  if (percent == null) {
    return <span className="text-muted-foreground">—</span>;
  }

  const requiredCount = point.requiredEvaluationCount ?? 1;

  if (variant === 'compact') {
    return (
      <div className={className}>
        <p className="text-center text-sm font-medium tabular-nums">{formatPercent(percent)} %</p>
        <div
          className="mx-auto mt-1 h-1 w-full max-w-[6.5rem] overflow-hidden rounded-full bg-muted"
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={percent}
          aria-label={`Fortschritt für ${point.pointName}`}
        >
          <div
            className="h-full rounded-full bg-primary transition-all"
            style={{ width: `${percent}%` }}
          />
        </div>
        <p className="mt-0.5 text-center text-xs tabular-nums text-muted-foreground">
          {point.feedbackCount}/{requiredCount}
        </p>
      </div>
    );
  }

  return (
    <div className={className}>
      <div className="flex items-center justify-between gap-2">
        <span className="text-sm font-medium tabular-nums">{formatPercent(percent)} %</span>
        <span className="text-xs tabular-nums text-muted-foreground">
          {point.feedbackCount}/{requiredCount}
        </span>
      </div>
      <div
        className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-muted"
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent}
        aria-label={`Fortschritt für ${point.pointName}`}
      >
        <div
          className="h-full rounded-full bg-primary transition-all"
          style={{ width: `${percent}%` }}
        />
      </div>
    </div>
  );
}
