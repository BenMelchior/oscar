import { useState, Fragment } from 'react';
import { Link } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { Switch } from '@/components/ui/switch';
import { Label } from '@/components/ui/label';
import { Alert } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { PageHeader } from '@/components/PageHeader';
import { fetchMe } from '@/lib/auth';
import {
  fetchUnits,
  fetchUnitRoster,
  type UnitItem,
  type UnitRoster,
  type RosterShift,
  type RosterAssignment,
} from '@/lib/api';
import { useQuery } from '@tanstack/react-query';
import { cn } from '@/lib/utils';
import { getStatusLabel, getStatusStyle } from '@/lib/roster-status';
import {
  Car,
  Loader2,
  Building2,
  Home,
  Activity,
  ChevronDown,
  ChevronUp,
  Shield,
} from 'lucide-react';

export function RostersPage() {
  const [showAll, setShowAll] = useState(false);
  const [expandedUnitId, setExpandedUnitId] = useState<string | null>(null);
  const { data: user } = useQuery({ queryKey: ['me'], queryFn: fetchMe });
  const canViewAll = user?.permissions?.includes('rosters:view_all') ?? false;

  const { data: expandedRoster, isLoading: rosterLoading } = useQuery({
    queryKey: ['roster', expandedUnitId],
    queryFn: () => fetchUnitRoster(expandedUnitId!),
    enabled: !!expandedUnitId,
  });

  function abbreviateName(displayName: string): string {
    const parts = displayName.trim().split(/\s+/);
    if (parts.length === 0) return '';
    if (parts.length === 1) return parts[0].toUpperCase();
    const firstInitial = parts[0].charAt(0).toUpperCase();
    const surname = parts.slice(1).join(' ').toUpperCase();
    return `${surname} ${firstInitial}.`;
  }

  function formatTimeRange(start: string, end: string): string {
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

  function isCurrentShift(shift: RosterShift): boolean {
    const now = new Date();
    const start = new Date(shift.startAt);
    const end = new Date(shift.endAt);
    return now >= start && now <= end;
  }

  function ExpandedShiftDetail({
    unitId,
    roster,
    isLoading,
    currentUserHandle,
    formatTimeRange,
    isCurrentShift,
    AssignmentChip,
  }: {
    unitId: string;
    roster: UnitRoster | undefined;
    isLoading: boolean;
    currentUserHandle: string | null;
    formatTimeRange: (s: string, e: string) => string;
    isCurrentShift: (s: RosterShift) => boolean;
    AssignmentChip: React.ComponentType<{
      assignment: RosterAssignment;
      currentUserHandle: string | null;
    }>;
  }) {
    if (roster?.unit?.id !== unitId) {
      // Roster is for different unit, still loading
      if (isLoading) {
        return (
          <div className="flex items-center gap-2 py-2 text-sm text-muted-foreground">
            <Loader2 className="h-4 w-4 animate-spin" />
            Chargement…
          </div>
        );
      }
      return null;
    }

    const currentShift = roster?.shifts?.find(isCurrentShift);
    if (!currentShift) {
      return (
        <div className="py-2 text-sm text-muted-foreground">
          Dienstplan nicht besetzt
        </div>
      );
    }

    return (
      <div className="rounded-lg border border-border bg-card p-4">
        <div className="mb-3 flex flex-col gap-1">
          <span className="font-medium text-foreground">
            {formatTimeRange(currentShift.startAt, currentShift.endAt)}
          </span>
        </div>
        <div className="space-y-2">
          {currentShift.assignments
            .sort((a, b) => a.positionOrder - b.positionOrder)
            .map((a) => (
              <div
                key={a.positionName}
                className="flex items-center justify-between gap-3 text-sm"
              >
                <span className="text-muted-foreground">{a.positionName}</span>
                {abbreviateName(a.userDisplayName) ? (
                  <AssignmentChip
                    assignment={a}
                    currentUserHandle={currentUserHandle}
                  />
                ) : (
                  <span className="text-muted-foreground text-sm">
                    Dienstplan nicht besetzt
                  </span>
                )}
              </div>
            ))}
        </div>
      </div>
    );
  }

  function AssignmentChip({
    assignment,
    currentUserHandle,
  }: {
    assignment: RosterAssignment;
    currentUserHandle: string | null;
  }) {
    const isCurrentUser =
      currentUserHandle &&
      assignment.userHandle?.toUpperCase() === currentUserHandle.toUpperCase();
    const abbrev = abbreviateName(assignment.userDisplayName);
    if (!abbrev) return null;
    return (
      <span
        className={cn(
          'inline-flex items-center justify-end gap-1.5 text-sm',
          isCurrentUser
            ? 'font-bold text-primary bg-primary/15 rounded px-1.5 py-0.5'
            : 'text-foreground'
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

  const { data: unitsRaw, isLoading, error } = useQuery({
    queryKey: ['units'],
    queryFn: fetchUnits,
  });

  // When user has view_all permission but switch is off, filter to their entities
  const units =
    unitsRaw && canViewAll && !showAll && user?.entityNames?.length
      ? unitsRaw.filter(
          (u) => u.entityName && user.entityNames.includes(u.entityName)
        )
      : unitsRaw ?? [];

  return (
    <AppLayout>
      <div className="space-y-6">
        <div className="flex flex-col gap-4">
          <PageHeader title="Dienstpläne" />
          {canViewAll && (
            <div className="flex items-center gap-2">
              <Switch
                id="show-all-units"
                checked={showAll}
                onCheckedChange={setShowAll}
              />
              <Label htmlFor="show-all-units" className="cursor-pointer text-sm">
                Alle Fahrzeuge anzeigen
              </Label>
            </div>
          )}
        </div>

        {isLoading && (
          <div className="flex items-center justify-center py-16">
            <Loader2 className="h-8 w-8 animate-spin text-muted-foreground" />
          </div>
        )}

        {error && (
          <Alert variant="destructive">
            {error instanceof Error ? error.message : 'Fahrzeuge konnten nicht geladen werden'}
          </Alert>
        )}

        {units && units.length === 0 && (
          <div className="rounded-lg border border-dashed border-border bg-muted/30 px-6 py-12 text-center">
            <Car className="mx-auto h-12 w-12 text-muted-foreground" />
            <h3 className="mt-4 text-sm font-medium text-foreground">Keine Fahrzeuge in deinen Einheiten</h3>
            <p className="mt-2 text-sm text-muted-foreground">Es werden nur Fahrzeuge aus deinen zugewiesenen Einheiten angezeigt.</p>
          </div>
        )}

        {units && units.length > 0 && (
          <div className="overflow-hidden rounded-lg border border-border">
            <div className="overflow-x-auto">
              <table className="w-full min-w-[400px]">
                <thead>
                  <tr className="border-b border-border bg-muted/50">
                    <th className="px-4 py-3 text-left text-sm font-medium text-foreground">
                      Fahrzeug
                    </th>
                    <th className="px-4 py-3 text-center text-sm font-medium text-foreground">
                      Status
                    </th>
                    <th className="hidden px-4 py-3 text-left text-sm font-medium text-foreground sm:table-cell">
                      Entity
                    </th>
                    <th className="w-10 px-2 py-3" aria-label="Aufklappen" />
                  </tr>
                </thead>
                <tbody>
                  {units.map((u: UnitItem) => {
                    const isExpanded = expandedUnitId === u.id;
                    return (
                      <Fragment key={u.id}>
                    <tr className="border-b border-border hover:bg-muted/30">
                      <td className="px-4 py-3">
                        <Link
                          to="/rosters/$unitId"
                          params={{ unitId: u.id }}
                          className="font-medium text-foreground flex items-center gap-2 hover:underline"
                        >
                          <Car className="h-4 w-4 text-muted-foreground" />
                          {u.name}
                        </Link>
                      </td>
                      <td className="px-4 py-3 text-center">
                        {u.currentShiftStatus ? (
                          <Badge variant="outline" className={cn('inline-flex items-center gap-1.5 border-transparent', getStatusStyle(u.currentShiftStatus).badgeClass)}>
                            <Activity className="h-3 w-3 shrink-0" />
                            {getStatusLabel(u.currentShiftStatus)}
                          </Badge>
                        ) : (
                          <span className="text-muted-foreground text-sm">
                            Dienstplan nicht besetzt
                          </span>
                        )}
                      </td>
                      <td className="hidden px-4 py-3 text-muted-foreground sm:table-cell">
                        <span className="flex items-center gap-2">
                        <Building2 className="h-4 w-4" />
                        {u.entityName ?? '—'}
                        </span>
                      </td>
                      <td className="w-10 px-2 py-3">
                        <button
                          type="button"
                          onClick={() =>
                            setExpandedUnitId(isExpanded ? null : u.id)
                          }
                          className="rounded p-1.5 text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                          aria-expanded={isExpanded}
                          aria-label={isExpanded ? 'Einklappen' : 'Aufklappen'}
                        >
                          {isExpanded ? (
                            <ChevronUp className="h-4 w-4" />
                          ) : (
                            <ChevronDown className="h-4 w-4" />
                          )}
                        </button>
                      </td>
                    </tr>
                    {isExpanded && (
                      <tr className="border-b border-border bg-muted/20">
                        <td colSpan={4} className="px-4 py-3">
                          <ExpandedShiftDetail
                            unitId={u.id}
                            roster={expandedRoster}
                            isLoading={rosterLoading}
                            currentUserHandle={user?.handle ?? null}
                            formatTimeRange={formatTimeRange}
                            isCurrentShift={isCurrentShift}
                            AssignmentChip={AssignmentChip}
                          />
                        </td>
                      </tr>
                    )}
                      </Fragment>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </div>
        )}
      </div>
    </AppLayout>
  );
}
