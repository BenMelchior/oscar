import { Home, Shield } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";
import type { RosterAssignment, RosterShift } from "@/lib/api";
import {
  abbreviateName,
  assignmentForPosition,
  positionColumnsForShifts,
} from "@/lib/roster-positions";
import { getStatusLabel, getStatusStyle } from "@/lib/roster-status";
import { cn } from "@/lib/utils";

function formatTimeRange(start: string, end: string): string {
  const s = new Date(start).toLocaleTimeString("fr-LU", {
    hour: "2-digit",
    minute: "2-digit",
  });
  const e = new Date(end).toLocaleTimeString("fr-LU", {
    hour: "2-digit",
    minute: "2-digit",
  });
  return `${s} – ${e}`;
}

function PersonName({
  assignment,
}: {
  assignment: RosterAssignment | undefined;
}) {
  if (!assignment?.userDisplayName) {
    return <span className="italic text-muted-foreground/70">Libre</span>;
  }
  return (
    <span
      className="flex min-w-0 items-center gap-1.5"
      title={assignment.userDisplayName}
    >
      {assignment.isBarracked && !assignment.asProfessional ? (
        <Home className="h-4 w-4 shrink-0" aria-label="Caserné" />
      ) : null}
      {assignment.asProfessional ? (
        <Shield className="h-4 w-4 shrink-0" aria-label="Professionnel" />
      ) : null}
      <span className="min-w-0 truncate">
        {abbreviateName(assignment.userDisplayName)}
      </span>
    </span>
  );
}

/**
 * An alarmed shift as one kiosk-style roster row: time and status, then a column per position.
 * `unitName` labels it when the alarm called several units.
 */
export function CalledShiftRoster({
  shift,
  unitName,
  highlightUserId,
}: {
  shift: RosterShift;
  unitName?: string;
  highlightUserId?: string | null;
}) {
  const columns = positionColumnsForShifts([shift]);
  const statusStyle = getStatusStyle(shift.status);

  return (
    <Card className="overflow-hidden">
      <div className="border-b border-border bg-muted/40 px-6 py-3">
        <h2 className="text-lg font-semibold text-foreground">
          Alarmierte Schicht
          {unitName ? (
            <span className="text-muted-foreground"> · {unitName}</span>
          ) : null}
        </h2>
      </div>
      <CardContent className="p-0">
        <div className="overflow-x-auto">
          <table className="w-full min-w-max border-collapse text-left text-base">
            <tbody>
              <tr>
                <td className="relative w-2 p-0">
                  <span
                    className={cn(
                      "absolute inset-y-0 left-0 w-1.5",
                      statusStyle.badgeClass,
                    )}
                    aria-hidden
                  />
                </td>
                <td className="whitespace-nowrap py-3 pl-3 pr-5 align-top tabular-nums">
                  <div className="flex flex-col gap-1">
                    <span className="font-semibold">
                      {formatTimeRange(shift.startAt, shift.endAt)}
                    </span>
                    <Badge
                      className={cn(
                        "w-fit border-0 text-xs font-medium",
                        statusStyle.badgeClass,
                      )}
                    >
                      {getStatusLabel(shift.status)}
                    </Badge>
                  </div>
                </td>
                {columns.map((col) => {
                  const a = assignmentForPosition(shift, col);
                  const highlighted =
                    !!highlightUserId && a?.userId === highlightUserId;
                  return (
                    <td
                      key={col}
                      className={cn(
                        "px-3 py-3 align-top",
                        highlighted && "bg-primary/10",
                      )}
                    >
                      <div className="flex min-w-0 flex-col gap-1">
                        <span className="text-sm font-medium text-muted-foreground">
                          {col}
                        </span>
                        <span className="font-semibold text-foreground">
                          <PersonName assignment={a} />
                        </span>
                      </div>
                    </td>
                  );
                })}
              </tr>
            </tbody>
          </table>
        </div>
      </CardContent>
    </Card>
  );
}
