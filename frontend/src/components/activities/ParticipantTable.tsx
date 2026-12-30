import { Fragment, useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  activityKeys,
  PARTICIPANT_STATE_LABELS,
  removeActivityParticipant,
  setActivityParticipant,
  type ActivityDetail,
  type ActivityParticipant,
  type ParticipantState,
} from "@/lib/activities-api";
import { SELECT_CLASS } from "@/lib/activity-form";
import { PARTICIPANT_STATE_TEXT } from "@/lib/participant-state-colors";
import { cn } from "@/lib/utils";
import {
  ParticipantCountsSummary,
  ParticipantStateBadge,
} from "@/components/activities/ActivityBadges";

const STATES: ParticipantState[] = ["present", "excused", "absent"];

// Sections in display order; "none" collects members without an answer.
type Section = ParticipantState | "none";
const SECTIONS: { key: Section; title: string; titleClass: string }[] = [
  {
    key: "present",
    title: "Anwesend",
    titleClass: PARTICIPANT_STATE_TEXT.present,
  },
  {
    key: "excused",
    title: "Abgemeldet",
    titleClass: PARTICIPANT_STATE_TEXT.excused,
  },
  {
    key: "absent",
    title: "Abwesend",
    titleClass: PARTICIPANT_STATE_TEXT.absent,
  },
  { key: "none", title: "Keine Antwort", titleClass: "text-foreground" },
];

// The select takes its state's color; options keep the default colors in the open list.
const SELECT_STATE_CLASS: Record<ParticipantState, string> = {
  present:
    "border-emerald-700/50 bg-emerald-50 text-emerald-800 dark:border-emerald-400/50 dark:bg-emerald-400/10 dark:text-emerald-300",
  excused:
    "border-orange-600/50 bg-orange-50 text-orange-800 dark:border-orange-400/50 dark:bg-orange-400/10 dark:text-orange-300",
  absent:
    "border-red-700/50 bg-red-50 text-red-800 dark:border-red-400/50 dark:bg-red-400/10 dark:text-red-300",
};

/** Privileged view: every group member with their state; managers set it per row. */
export function ParticipantTable({
  activity,
  canManage,
}: {
  activity: ActivityDetail;
  canManage: boolean;
}) {
  const queryClient = useQueryClient();
  const [rowError, setRowError] = useState<{
    userId: string;
    message: string;
  } | null>(null);
  const participants = activity.participants ?? [];
  const editable = canManage && activity.closedAt === null;

  const setMutation = useMutation({
    mutationFn: async ({
      userId,
      state,
    }: {
      userId: string;
      state: ParticipantState | "";
    }): Promise<void> => {
      if (state === "") {
        await removeActivityParticipant(activity.id, userId);
      } else {
        await setActivityParticipant(activity.id, userId, state);
      }
    },
    onSuccess: () => {
      setRowError(null);
      queryClient.invalidateQueries({ queryKey: activityKeys.all });
    },
    onError: (err: Error, variables) => {
      setRowError({ userId: variables.userId, message: err.message });
    },
  });

  const colSpan = editable ? 3 : 2;
  const counts = {
    present: participants.filter((p) => p.state === "present").length,
    excused: participants.filter((p) => p.state === "excused").length,
    absent: participants.filter((p) => p.state === "absent").length,
  };

  return (
    <Card className="overflow-hidden">
      <CardContent className="p-0">
        <div className="flex flex-wrap items-center justify-between gap-2 px-5 py-4">
          <h2 className="text-lg font-semibold">Teilnehmer</h2>
          <p className="text-sm">
            <ParticipantCountsSummary counts={counts} />
          </p>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead className="bg-muted/50">
              <tr>
                <th className="px-4 py-3 text-left font-medium">Mitglied</th>
                <th className="px-4 py-3 text-left font-medium">Status</th>
                {editable ? (
                  <th className="px-4 py-3 text-left font-medium">Setzen</th>
                ) : null}
              </tr>
            </thead>
            <tbody>
              {participants.length === 0 ? (
                <tr>
                  <td
                    className="px-4 py-6 text-muted-foreground"
                    colSpan={colSpan}
                  >
                    Die Gruppe hat keine aktiven Mitglieder.
                  </td>
                </tr>
              ) : (
                SECTIONS.map((section) => {
                  const rows = participants.filter(
                    (p) => (p.state ?? "none") === section.key,
                  );
                  return (
                    <Fragment key={section.key}>
                      <tr className="border-t bg-muted/30">
                        <th
                          scope="colgroup"
                          colSpan={colSpan}
                          className={`px-4 py-2 text-left font-semibold ${section.titleClass}`}
                        >
                          {section.title}
                          <span className="ml-2 tabular-nums">
                            ({rows.length})
                          </span>
                        </th>
                      </tr>
                      {rows.map((p) => (
                        <ParticipantRow
                          key={p.userId}
                          participant={p}
                          editable={editable}
                          pending={
                            setMutation.isPending &&
                            setMutation.variables?.userId === p.userId
                          }
                          error={
                            rowError?.userId === p.userId
                              ? rowError.message
                              : null
                          }
                          onChange={(state) =>
                            setMutation.mutate({ userId: p.userId, state })
                          }
                        />
                      ))}
                    </Fragment>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </CardContent>
    </Card>
  );
}

function ParticipantRow({
  participant,
  editable,
  pending,
  error,
  onChange,
}: {
  participant: ActivityParticipant;
  editable: boolean;
  pending: boolean;
  error: string | null;
  onChange: (state: ParticipantState | "") => void;
}) {
  return (
    <tr className="border-t">
      <td className="px-4 py-3">
        <div className="font-medium">{participant.displayName}</div>
        <div className="text-xs text-muted-foreground">
          {participant.handle}
          {!participant.isMember ? " · nicht mehr in der Gruppe" : ""}
        </div>
      </td>
      <td className="px-4 py-3">
        <div className="flex flex-wrap items-center gap-2">
          <ParticipantStateBadge state={participant.state} />
          {participant.source === "survey" ? (
            <span className="text-xs text-muted-foreground">per Umfrage</span>
          ) : null}
        </div>
        {error ? (
          <p className="mt-1 text-xs text-destructive" role="alert">
            {error}
          </p>
        ) : null}
      </td>
      {editable ? (
        <td className="px-4 py-3">
          {participant.isMember ? (
            <select
              className={cn(
                SELECT_CLASS,
                "max-w-[12rem] font-medium [&>option]:bg-background [&>option]:text-foreground",
                participant.state
                  ? SELECT_STATE_CLASS[participant.state]
                  : null,
              )}
              value={participant.state ?? ""}
              disabled={pending}
              aria-label={`Status von ${participant.displayName}`}
              onChange={(e) =>
                onChange(e.target.value as ParticipantState | "")
              }
            >
              <option value="">Keine Antwort</option>
              {STATES.map((s) => (
                <option key={s} value={s}>
                  {PARTICIPANT_STATE_LABELS[s]}
                </option>
              ))}
            </select>
          ) : (
            // Former members can only be cleared: the backend refuses new states for them.
            <Button
              size="sm"
              variant="outline"
              disabled={pending}
              onClick={() => onChange("")}
            >
              Status entfernen
            </Button>
          )}
        </td>
      ) : null}
    </tr>
  );
}
