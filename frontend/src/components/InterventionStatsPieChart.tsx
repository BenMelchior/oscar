import { useMemo } from 'react';
import {
  buildInterventionPieSlices,
  describePieSlice,
  formatPiePercentage,
  type InterventionPieSlice,
} from '@/lib/intervention-stats-chart';
import type { InterventionStatsByUnitItem } from '@/lib/api';
import { cn } from '@/lib/utils';

const SIZE = 220;
const CX = SIZE / 2;
const CY = SIZE / 2;
const RADIUS = 92;

function PieLegend({ slices }: { slices: InterventionPieSlice[] }) {
  return (
    <ul className="space-y-2">
      {slices.map((slice) => (
        <li key={slice.id} className="flex items-start gap-2.5 text-sm">
          <span
            className="mt-1 h-3 w-3 shrink-0 rounded-full"
            style={{ backgroundColor: slice.color }}
            aria-hidden
          />
          <span className="min-w-0 flex-1">
            <span className="font-medium text-foreground">{slice.label}</span>
            {slice.sublabel ? (
              <span className="block text-xs text-muted-foreground">{slice.sublabel}</span>
            ) : null}
          </span>
          <span className="shrink-0 tabular-nums text-muted-foreground">
            {slice.value}{' '}
            <span className="text-xs">({formatPiePercentage(slice.percentage)}%)</span>
          </span>
        </li>
      ))}
    </ul>
  );
}

export function InterventionStatsPieChart({ units }: { units: InterventionStatsByUnitItem[] }) {
  const slices = useMemo(() => buildInterventionPieSlices(units), [units]);

  if (slices.length === 0) {
    return (
      <p className="py-10 text-center text-sm text-muted-foreground">
        Keine Einsätze in diesem Zeitraum
      </p>
    );
  }

  return (
    <div className="flex flex-col items-center gap-6 py-4">
      <svg
        viewBox={`0 0 ${SIZE} ${SIZE}`}
        className="h-52 w-52 shrink-0"
        role="img"
        aria-label="Einsatzverteilung nach Fahrzeug"
      >
        {slices.map((slice) => (
          <path
            key={slice.id}
            d={describePieSlice(CX, CY, RADIUS, slice.startAngle, slice.endAngle)}
            fill={slice.color}
            className={cn('transition-opacity hover:opacity-80')}
          >
            <title>
              {slice.label}: {slice.value} ({formatPiePercentage(slice.percentage)}%)
            </title>
          </path>
        ))}
      </svg>
      <div className="w-full max-w-sm px-1">
        <PieLegend slices={slices} />
      </div>
    </div>
  );
}
