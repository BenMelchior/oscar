import { Link } from '@tanstack/react-router';
import { Activity, Car, Clock, Home, Shield } from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { Card } from '@/components/ui/card';
import type { RosterAssignment, ShiftListItem } from '@/lib/api';
import { getStatusLabel, getStatusStyle } from '@/lib/roster-status';
import { cn } from '@/lib/utils';

function abbreviateName(displayName: string): string {
  const parts = displayName.trim().split(/\s+/);
  if (parts.length === 0) return '';
  if (parts.length === 1) return parts[0].toUpperCase();
  const firstInitial = parts[0].charAt(0).toUpperCase();
  const surname = parts.slice(1).join(' ').toUpperCase();
  return `${surname} ${firstInitial}.`;
}

export function formatShiftTimeRange(start: string, end: string): string {
  const s = new Date(start).toLocaleTimeString('fr-LU', {
    hour: '2-digit',
    minute: '2-digit',
  });
  const e = new Date(end).toLocaleTimeString('fr-LU', {
    hour: '2-digit',
    minute: '2-digit',
  });
  return `${s} - ${e}`;
}

export function formatShiftDateRange(start: string, end: string): string {
  const ds = new Date(start).toLocaleDateString('de-DE', {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
  });
  const de = new Date(end).toLocaleDateString('de-DE', {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
  });
  if (ds === de) return ds;
  return `${ds} – ${de}`;
}

export function ShiftAssignmentChip({
  assignment,
  highlightHandle,
  secondaryHighlightHandle,
}: {
  assignment: RosterAssignment;
  highlightHandle: string | null;
  secondaryHighlightHandle?: string | null;
}) {
  const handle = assignment.userHandle?.toUpperCase();
  const isPrimary =
    !!highlightHandle && handle === highlightHandle.toUpperCase();
  const isSecondary =
    !isPrimary &&
    !!secondaryHighlightHandle &&
    handle === secondaryHighlightHandle.toUpperCase();
  const abbrev = abbreviateName(assignment.userDisplayName);
  if (!abbrev) return null;
  return (
    <span
      className={cn(
        'inline-flex items-center gap-1 text-xs',
        isPrimary
          ? 'font-bold text-primary bg-primary/15 rounded px-1.5 py-0.5'
          : isSecondary
            ? 'font-semibold text-primary/90 bg-primary/8 rounded px-1.5 py-0.5 ring-1 ring-primary/20'
            : 'text-muted-foreground'
      )}
    >
      {assignment.isBarracked && !assignment.asProfessional && (
        <Home className="h-3 w-3 shrink-0" aria-label="Caserné" />
      )}
      {assignment.asProfessional && (
        <Shield className="h-3 w-3 shrink-0" aria-label="Professionnel" />
      )}
      {abbrev}
    </span>
  );
}

export type ShiftListCardProps = {
  item: ShiftListItem;
  highlightHandle: string | null;
  selectable?: boolean;
  selected?: boolean;
  onToggleSelected?: () => void;
};

export function ShiftListCard({
  item,
  highlightHandle,
  selectable,
  selected,
  onToggleSelected,
}: ShiftListCardProps) {
  return (
    <Card
      className={cn(
        'overflow-hidden transition-colors',
        selectable && selected && 'ring-2 ring-primary ring-offset-2 ring-offset-background'
      )}
    >
      <div className="flex flex-wrap items-center gap-3 border-b border-border bg-muted/40 px-5 py-4">
        {selectable && (
          <label className="inline-flex cursor-pointer items-center gap-2 text-sm font-medium">
            <input
              type="checkbox"
              className="h-4 w-4 rounded border-border accent-primary"
              checked={!!selected}
              onChange={() => onToggleSelected?.()}
            />
            Auswahl
          </label>
        )}
        <Link
          to="/rosters/$unitId"
          params={{ unitId: item.unit.id }}
          className="flex items-center gap-2 font-medium text-foreground hover:underline"
        >
          <Car className="h-4 w-4 shrink-0 text-muted-foreground" />
          {item.unit.name}
        </Link>
        {item.unit.entityName && (
          <span className="text-sm text-muted-foreground">{item.unit.entityName}</span>
        )}
        <span className="inline-flex items-center gap-1.5 text-sm text-muted-foreground">
          <Clock className="h-4 w-4" />
          {formatShiftDateRange(item.shift.startAt, item.shift.endAt)}
          <span className="text-muted-foreground/80">·</span>
          {formatShiftTimeRange(item.shift.startAt, item.shift.endAt)}
        </span>
        <Badge
          variant="outline"
          className={cn(
            'inline-flex items-center gap-1 border-transparent',
            getStatusStyle(item.shift.status).badgeClass
          )}
        >
          <Activity className="h-3 w-3 shrink-0" />
          {getStatusLabel(item.shift.status)}
        </Badge>
      </div>
      <div className="p-5">
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
          {item.shift.assignments
            .slice()
            .sort((a, b) => a.positionOrder - b.positionOrder)
            .map((a) => (
              <div
                key={`${item.shift.id}-${a.positionName}`}
                className={cn(
                  'rounded-xl border px-4 py-3',
                  abbreviateName(a.userDisplayName)
                    ? 'border-border bg-background/50'
                    : 'border-dashed border-muted-foreground/40 bg-muted/30'
                )}
              >
                <div className="text-xs font-medium uppercase tracking-wide text-muted-foreground">
                  {a.positionName}
                </div>
                <div className="mt-0.5 min-h-[1.25rem]">
                  {abbreviateName(a.userDisplayName) ? (
                    <ShiftAssignmentChip assignment={a} highlightHandle={highlightHandle} />
                  ) : (
                    <span className="text-xs italic text-muted-foreground/70">Libre</span>
                  )}
                </div>
              </div>
            ))}
        </div>
      </div>
    </Card>
  );
}
