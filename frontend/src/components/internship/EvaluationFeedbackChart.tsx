import { useMemo } from 'react';
import type { MemberInternshipEvaluationFeedbackItem } from '@/lib/api';

const CHART_WIDTH = 720;
const CHART_HEIGHT = 220;
const PADDING = { top: 16, right: 20, bottom: 36, left: 40 };
const Y_MIN = 1;
const Y_MAX = 5;

function computeMedian(values: number[]): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  if (sorted.length % 2 === 0) {
    return (sorted[mid - 1]! + sorted[mid]!) / 2;
  }
  return sorted[mid]!;
}

function formatMedian(value: number): string {
  return new Intl.NumberFormat('de-DE', {
    minimumFractionDigits: Number.isInteger(value) ? 0 : 1,
    maximumFractionDigits: 1,
  }).format(value);
}

function chronologicalFeedbacks(
  feedbacks: MemberInternshipEvaluationFeedbackItem[]
): MemberInternshipEvaluationFeedbackItem[] {
  return [...feedbacks].sort((a, b) => {
    const timeA = a.completedAt ? new Date(a.completedAt).getTime() : 0;
    const timeB = b.completedAt ? new Date(b.completedAt).getTime() : 0;
    if (timeA !== timeB) return timeA - timeB;
    return a.requestId.localeCompare(b.requestId);
  });
}

export function EvaluationFeedbackChart({
  feedbacks,
}: {
  feedbacks: MemberInternshipEvaluationFeedbackItem[];
}) {
  const chartPoints = useMemo(() => {
    return chronologicalFeedbacks(feedbacks).map((feedback, index) => ({
      index: index + 1,
      stars: feedback.stars,
    }));
  }, [feedbacks]);

  const median = useMemo(
    () => computeMedian(chartPoints.map((point) => point.stars)),
    [chartPoints]
  );

  const plotWidth = CHART_WIDTH - PADDING.left - PADDING.right;
  const plotHeight = CHART_HEIGHT - PADDING.top - PADDING.bottom;

  const xScale = (index: number) => {
    if (chartPoints.length === 1) {
      return PADDING.left + plotWidth / 2;
    }
    return PADDING.left + ((index - 1) / (chartPoints.length - 1)) * plotWidth;
  };

  const yScale = (stars: number) =>
    PADDING.top + plotHeight - ((stars - Y_MIN) / (Y_MAX - Y_MIN)) * plotHeight;

  const linePoints = chartPoints.map((point) => `${xScale(point.index)},${yScale(point.stars)}`).join(' ');
  const medianY = yScale(median);
  const yTicks = [1, 2, 3, 4, 5];

  return (
    <div className="w-full">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
        <span className="font-medium uppercase tracking-wide">Bewertungsverlauf</span>
        <div className="flex flex-wrap items-center gap-4">
          <span className="inline-flex items-center gap-2">
            <span className="h-0.5 w-5 rounded-full bg-amber-400" aria-hidden />
            Sterne
          </span>
          <span className="inline-flex items-center gap-2">
            <span
              className="h-0 w-5 border-t-2 border-dashed border-muted-foreground"
              aria-hidden
            />
            Median ({formatMedian(median)})
          </span>
        </div>
      </div>

      <svg
        viewBox={`0 0 ${CHART_WIDTH} ${CHART_HEIGHT}`}
        className="h-[220px] w-full"
        role="img"
        aria-label={`Bewertungsverlauf mit Median ${formatMedian(median)}`}
      >
        {yTicks.map((tick) => {
          const y = yScale(tick);
          return (
            <g key={tick}>
              <line
                x1={PADDING.left}
                y1={y}
                x2={CHART_WIDTH - PADDING.right}
                y2={y}
                className="stroke-border"
                strokeWidth={1}
              />
              <text
                x={PADDING.left - 10}
                y={y + 4}
                textAnchor="end"
                className="fill-muted-foreground text-[11px]"
              >
                {tick}
              </text>
            </g>
          );
        })}

        <line
          x1={PADDING.left}
          y1={medianY}
          x2={CHART_WIDTH - PADDING.right}
          y2={medianY}
          className="stroke-muted-foreground"
          strokeWidth={1.5}
          strokeDasharray="6 4"
        />

        {chartPoints.length > 1 && (
          <polyline
            points={linePoints}
            fill="none"
            className="stroke-amber-400"
            strokeWidth={2}
            strokeLinejoin="round"
            strokeLinecap="round"
          />
        )}

        {chartPoints.map((point) => (
          <g key={point.index}>
            <circle
              cx={xScale(point.index)}
              cy={yScale(point.stars)}
              r={5}
              className="fill-amber-400 stroke-background"
              strokeWidth={2}
            />
            <text
              x={xScale(point.index)}
              y={CHART_HEIGHT - 12}
              textAnchor="middle"
              className="fill-muted-foreground text-[11px] tabular-nums"
            >
              {point.index}
            </text>
          </g>
        ))}

        <text
          x={CHART_WIDTH / 2}
          y={CHART_HEIGHT - 2}
          textAnchor="middle"
          className="fill-muted-foreground text-[11px]"
        >
          Bewertung Nr.
        </text>
      </svg>
    </div>
  );
}
