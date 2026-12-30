import { Link } from '@tanstack/react-router';
import { Activity, Car } from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { Card } from '@/components/ui/card';
import {
  formatShiftDateRange,
  formatShiftTimeRange,
  ShiftAssignmentChip,
} from '@/components/ShiftListCard';
import type { ShiftContiguousBlock } from '@/lib/shift-blocks';
import { mergeSameTeamContiguousRows, positionColumnsForBlock } from '@/lib/shift-blocks';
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

function blockOverallSpan(segments: ShiftContiguousBlock['segments']) {
  const starts = segments.map((s) => new Date(s.shift.startAt).getTime());
  const ends = segments.map((s) => new Date(s.shift.endAt).getTime());
  const i0 = new Date(Math.min(...starts)).toISOString();
  const i1 = new Date(Math.max(...ends)).toISOString();
  return { startIso: i0, endIso: i1 };
}

export function ShiftContiguousBlockTable({
  block,
  highlightHandle,
  secondaryHighlightHandle,
  selectable,
  selectedShiftIds,
  disabledShiftIds,
  onToggleRowShiftIds,
  onToggleEntireBlock,
  showContiguousSummary = true,
}: {
  block: ShiftContiguousBlock;
  highlightHandle: string | null;
  secondaryHighlightHandle?: string | null;
  selectable?: boolean;
  selectedShiftIds?: Set<string>;
  disabledShiftIds?: Set<string>;
  onToggleRowShiftIds?: (shiftIds: string[]) => void;
  onToggleEntireBlock?: () => void;
  /** When false, hides the combined “Zusammenhaengend” span in the card header. */
  showContiguousSummary?: boolean;
}) {
  const { unit, segments } = block;
  const rows = mergeSameTeamContiguousRows(segments);
  const columns = positionColumnsForBlock(segments);
  const overall =
    showContiguousSummary && segments.length > 1 ? blockOverallSpan(segments) : null;

  const blockShiftIds = segments.map((s) => s.shift.id);
  const selectableBlockShiftIds = disabledShiftIds
    ? blockShiftIds.filter((id) => !disabledShiftIds.has(id))
    : blockShiftIds;
  const blockAllOn =
    !!selectable &&
    !!selectedShiftIds &&
    selectableBlockShiftIds.length > 0 &&
    selectableBlockShiftIds.every((id) => selectedShiftIds.has(id));
  const blockSomeOn =
    !!selectable &&
    !!selectedShiftIds &&
    selectableBlockShiftIds.some((id) => selectedShiftIds.has(id)) &&
    !blockAllOn;
  const blockSelectionDisabled = selectableBlockShiftIds.length === 0;

  return (
    <Card className="overflow-hidden">
      <div className="flex flex-col gap-1 border-b border-border bg-muted/40 px-5 py-4 sm:flex-row sm:flex-wrap sm:items-center sm:gap-3">
        {selectable && selectedShiftIds && onToggleEntireBlock && (
          <div className="flex shrink-0 items-center">
            <input
              type="checkbox"
              className="h-4 w-4 rounded border-border accent-primary"
              checked={blockAllOn}
              disabled={blockSelectionDisabled}
              ref={(el) => {
                if (el) el.indeterminate = blockSomeOn;
              }}
              onChange={onToggleEntireBlock}
              aria-label="Gesamten Schichtblock auswählen"
            />
          </div>
        )}
        <Link
          to="/rosters/$unitId"
          params={{ unitId: unit.id }}
          className="flex items-center gap-2 font-medium text-foreground hover:underline"
        >
          <Car className="h-4 w-4 shrink-0 text-muted-foreground" />
          {unit.name}
        </Link>
        {unit.entityName && (
          <span className="text-sm text-muted-foreground">{unit.entityName}</span>
        )}
        {overall && (
          <span className="text-xs text-muted-foreground sm:ml-auto">
            Zusammenhaengend: {formatShiftDateRange(overall.startIso, overall.endIso)} ·{' '}
            {formatShiftTimeRange(overall.startIso, overall.endIso)}
          </span>
        )}
      </div>
      <div className="space-y-3 p-2 sm:p-4 md:hidden">
        {rows.map((row) => (
          <div
            key={row.rowKey}
            className="rounded-lg border border-border bg-card p-4"
          >
            <div className="mb-3 font-medium text-foreground tabular-nums">
              {formatShiftTimeRange(row.startAt, row.endAt)}
            </div>
            <div className="space-y-2">
              {columns.map((c) => {
                const a = row.assignments.find((x) => x.positionName === c.name);
                return (
                  <div
                    key={c.name}
                    className="flex items-center justify-between gap-3 text-sm"
                  >
                    <span className="text-muted-foreground">{c.name}</span>
                    {a && abbreviateName(a.userDisplayName) ? (
                      <ShiftAssignmentChip
                        assignment={a}
                        highlightHandle={highlightHandle}
                        secondaryHighlightHandle={secondaryHighlightHandle}
                      />
                    ) : (
                      <span />
                    )}
                  </div>
                );
              })}
            </div>
          </div>
        ))}
      </div>
      <div className="hidden overflow-x-auto p-2 sm:p-4 md:block">
        <table className="w-full min-w-[28rem] table-fixed border-collapse text-sm">
          <colgroup>
            {selectable && <col className="w-[2.75rem]" />}
            <col className="w-[7rem]" />
            <col className="w-[7rem]" />
            {columns.map((c) => (
              <col key={c.name} />
            ))}
          </colgroup>
          <thead>
            <tr className="border-b border-border bg-muted/30">
              {selectable && (
                <th className="w-10 px-1 py-2" aria-label="Auswahl" />
              )}
              <th className="px-2 py-2 text-left text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                Zeitraum
              </th>
              <th className="px-2 py-2 text-left text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                Status
              </th>
              {columns.map((c) => (
                <th
                  key={c.name}
                  className="min-w-0 px-3 py-2.5 text-left text-xs font-semibold uppercase tracking-wide text-muted-foreground"
                >
                  {c.name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => {
              const ids = row.shiftIds;
              const selectableIds = disabledShiftIds
                ? ids.filter((id) => !disabledShiftIds.has(id))
                : ids;
              const rowDisabled = selectableIds.length === 0;
              const allOn =
                selectable &&
                selectedShiftIds &&
                selectableIds.length > 0 &&
                selectableIds.every((id) => selectedShiftIds.has(id));
              const someOn =
                selectable &&
                selectedShiftIds &&
                selectableIds.some((id) => selectedShiftIds.has(id)) &&
                !allOn;
              return (
              <tr
                key={row.rowKey}
                className={cn(
                  'border-b border-border/70 last:border-b-0 hover:bg-muted/20',
                  rowDisabled && 'opacity-60'
                )}
              >
                {selectable && selectedShiftIds && onToggleRowShiftIds && (
                  <td className="px-1 py-2.5 align-top">
                    <input
                      type="checkbox"
                      className="h-4 w-4 rounded border-border accent-primary"
                      checked={!!allOn}
                      disabled={rowDisabled}
                      ref={(el) => {
                        if (el) el.indeterminate = !!someOn;
                      }}
                      onChange={() => onToggleRowShiftIds(selectableIds)}
                      aria-label={
                        rowDisabled
                          ? 'Schicht bereits in einer Anfrage enthalten'
                          : 'Schicht auswählen'
                      }
                    />
                  </td>
                )}
                <td className="px-2 py-2.5 align-top whitespace-nowrap text-foreground tabular-nums">
                  {formatShiftTimeRange(row.startAt, row.endAt)}
                </td>
                <td className="px-2 py-2.5 align-top">
                  <Badge
                    variant="outline"
                    className={cn(
                      'inline-flex max-w-full items-center gap-0.5 border-transparent px-1.5 py-0 text-[0.65rem] leading-tight whitespace-nowrap',
                      getStatusStyle(row.status).badgeClass
                    )}
                  >
                    <Activity className="h-2.5 w-2.5 shrink-0" />
                    {getStatusLabel(row.status)}
                  </Badge>
                </td>
                {columns.map((c) => {
                  const a = row.assignments.find((x) => x.positionName === c.name);
                  return (
                    <td key={c.name} className="min-w-0 px-3 py-3 align-top">
                      {a && abbreviateName(a.userDisplayName) ? (
                        <ShiftAssignmentChip
                        assignment={a}
                        highlightHandle={highlightHandle}
                        secondaryHighlightHandle={secondaryHighlightHandle}
                      />
                      ) : (
                        <span className="text-xs italic text-muted-foreground/80">Libre</span>
                      )}
                    </td>
                  );
                })}
              </tr>
            );
            })}
          </tbody>
        </table>
      </div>
    </Card>
  );
}
