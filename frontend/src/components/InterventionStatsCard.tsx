import { useMemo, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Alert } from '@/components/ui/alert';
import { Card, CardContent } from '@/components/ui/card';
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import {
  fetchInterventionStatsByUnit,
  INTERVENTION_STATS_PERIOD_LABELS,
  type InterventionStats,
  type InterventionStatsPeriod,
} from '@/lib/api';
import { InterventionStatsPieChart } from '@/components/InterventionStatsPieChart';
import { Loader2, Siren } from 'lucide-react';

function filterUnitsByEntity<T extends { entityName: string | null }>(
  units: T[],
  canViewAll: boolean,
  entityNames: string[]
): T[] {
  if (!canViewAll || entityNames.length === 0) return units;
  return units.filter((u) => u.entityName && entityNames.includes(u.entityName));
}

function StatButton({
  value,
  label,
  showIcon,
  onClick,
}: {
  value: number;
  label: string;
  showIcon?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="flex flex-col items-center justify-center gap-1 px-5 py-8 transition-colors hover:bg-muted/50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
    >
      {showIcon ? (
        <Siren className="mb-1 h-5 w-5 text-muted-foreground" aria-hidden />
      ) : null}
      <span className="text-3xl font-bold tabular-nums">{value}</span>
      <span className="text-sm text-muted-foreground">{label}</span>
    </button>
  );
}

function ByUnitDialog({
  period,
  open,
  onOpenChange,
  canViewAll,
  entityNames,
}: {
  period: InterventionStatsPeriod | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  canViewAll: boolean;
  entityNames: string[];
}) {
  const { data, isLoading, error } = useQuery({
    queryKey: ['intervention-stats-by-unit', period],
    queryFn: () => fetchInterventionStatsByUnit(period!),
    enabled: open && period != null,
  });

  const units = useMemo(
    () => filterUnitsByEntity(data?.units ?? [], canViewAll, entityNames),
    [data?.units, canViewAll, entityNames]
  );

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[min(32rem,85vh)] max-w-md overflow-hidden p-0">
        <DialogHeader className="border-b border-border px-5 py-4">
          <DialogTitle>
            {period ? INTERVENTION_STATS_PERIOD_LABELS[period] : 'Einsatzstatistik'}
          </DialogTitle>
          {data != null ? (
            <p className="text-sm text-muted-foreground">
              {data.total} Einsätze gesamt
            </p>
          ) : null}
        </DialogHeader>
        <div className="max-h-[min(24rem,60vh)] overflow-y-auto px-5 py-2">
          {isLoading ? (
            <div className="flex items-center justify-center gap-2 py-10">
              <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
              <span className="text-sm text-muted-foreground">Wird geladen...</span>
            </div>
          ) : null}
          {error ? (
            <Alert variant="destructive" className="my-4">
              {error instanceof Error ? error.message : 'Statistik konnte nicht geladen werden'}
            </Alert>
          ) : null}
          {!isLoading && !error && units.length === 0 ? (
            <p className="py-10 text-center text-sm text-muted-foreground">
              Keine Fahrzeuge gefunden
            </p>
          ) : null}
          {!isLoading && !error && units.length > 0 ? (
            <InterventionStatsPieChart units={units} />
          ) : null}
        </div>
      </DialogContent>
    </Dialog>
  );
}

export function InterventionStatsCard({
  stats,
  isLoading,
  error,
  canViewAll,
  entityNames,
}: {
  stats: InterventionStats | undefined;
  isLoading: boolean;
  error: unknown;
  canViewAll: boolean;
  entityNames: string[];
}) {
  const [selectedPeriod, setSelectedPeriod] = useState<InterventionStatsPeriod | null>(null);

  if (isLoading) {
    return (
      <Card>
        <CardContent className="flex items-center justify-center gap-2 py-12">
          <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
          <span className="text-sm text-muted-foreground">Wird geladen...</span>
        </CardContent>
      </Card>
    );
  }

  if (error) {
    return (
      <Card>
        <CardContent className="px-5 py-4">
          <Alert variant="destructive">
            {error instanceof Error ? error.message : 'Statistik konnte nicht geladen werden'}
          </Alert>
        </CardContent>
      </Card>
    );
  }

  return (
    <>
      <Card>
        <CardContent className="grid grid-cols-3 divide-x divide-border p-0">
          <StatButton
            value={stats?.today ?? 0}
            label="Heute"
            showIcon
            onClick={() => setSelectedPeriod('today')}
          />
          <StatButton
            value={stats?.thisWeek ?? 0}
            label="Diese Woche"
            onClick={() => setSelectedPeriod('week')}
          />
          <StatButton
            value={stats?.thisMonth ?? 0}
            label="Dieser Monat"
            onClick={() => setSelectedPeriod('month')}
          />
        </CardContent>
      </Card>
      <ByUnitDialog
        period={selectedPeriod}
        open={selectedPeriod != null}
        onOpenChange={(open) => {
          if (!open) setSelectedPeriod(null);
        }}
        canViewAll={canViewAll}
        entityNames={entityNames}
      />
    </>
  );
}
