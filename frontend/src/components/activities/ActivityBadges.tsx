import { Badge } from "@/components/ui/badge";
import { PARTICIPANT_STATE_TEXT } from "@/lib/participant-state-colors";
import {
  PARTICIPANT_STATE_LABELS,
  SURVEY_STATE_LABELS,
  type ParticipantCounts,
  type ParticipantState,
  type SurveyState,
} from "@/lib/activities-api";

type BadgeVariant =
  | "default"
  | "secondary"
  | "success"
  | "warning"
  | "destructive"
  | "info"
  | "outline";

function participantVariant(state: ParticipantState): BadgeVariant {
  switch (state) {
    case "present":
      return "success";
    case "excused":
      return "warning";
    case "absent":
      return "destructive";
  }
}

export function ParticipantStateBadge({
  state,
}: {
  state: ParticipantState | null;
}) {
  if (!state) {
    return <Badge variant="outline">Keine Antwort</Badge>;
  }
  return (
    <Badge variant={participantVariant(state)}>
      {PARTICIPANT_STATE_LABELS[state]}
    </Badge>
  );
}

function surveyVariant(state: SurveyState): BadgeVariant {
  switch (state) {
    case "open":
      return "info";
    case "closed":
      return "secondary";
    case "not_started":
      return "outline";
  }
}

export function SurveyStateBadge({ state }: { state: SurveyState }) {
  if (state === "not_started") return null;
  return (
    <Badge variant={surveyVariant(state)}>{SURVEY_STATE_LABELS[state]}</Badge>
  );
}

export function ActivityClosedBadge({ closedAt }: { closedAt: string | null }) {
  if (!closedAt) return null;
  return <Badge variant="secondary">Abgeschlossen</Badge>;
}

/** "anwesend / abgemeldet / abwesend", each number in its answer's color. */
export function ParticipantCountsSummary({
  counts,
}: {
  counts: ParticipantCounts;
}) {
  const states: ParticipantState[] = ["present", "excused", "absent"];
  return (
    <span
      className="font-semibold tabular-nums"
      title={states.map((s) => PARTICIPANT_STATE_LABELS[s]).join(" / ")}
    >
      {states.map((s, i) => (
        <span key={s}>
          {i > 0 ? <span className="text-muted-foreground"> / </span> : null}
          <span className={PARTICIPANT_STATE_TEXT[s]}>{counts[s]}</span>
        </span>
      ))}
    </span>
  );
}
