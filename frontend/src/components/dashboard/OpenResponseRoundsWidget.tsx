import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Check, Clock, Loader2, X } from "lucide-react";

import { ResponseCountBoxes } from "@/components/interventions/ResponseCountBoxes";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { useNowTick } from "@/lib/roster-time";
import {
  ALARM_RESPONSE_BUTTON_LABELS,
  alarmResponseKeys,
  applyAlarmResponse,
  fetchPendingAlarmResponses,
  formatAlarmResponseDateTime,
  formatAlarmResponseTime,
  submitAlarmResponse,
  type AlarmResponseAnswer,
  type PendingAlarmResponse,
} from "@/lib/alarm-responses-api";

const ANSWERS: Array<{ answer: AlarmResponseAnswer; icon: typeof Check }> = [
  { answer: "coming", icon: Check },
  { answer: "coming_later", icon: Clock },
  { answer: "not_coming", icon: X },
];

function OpenResponseRound({ item }: { item: PendingAlarmResponse }) {
  const queryClient = useQueryClient();
  const respondMutation = useMutation({
    mutationFn: (answer: AlarmResponseAnswer) =>
      submitAlarmResponse(item.alarmId, answer),
    onSuccess: (context) => applyAlarmResponse(queryClient, context),
  });
  const pending = respondMutation.isPending;
  const info = [item.unitName, item.incidentNumber]
    .filter((part): part is string => !!part)
    .join(" · ");

  return (
    <Card className="border-destructive/40">
      <CardContent className="space-y-4 p-5">
        <div className="space-y-1">
          <h2 className="text-lg font-semibold">
            Rückmeldung: {item.keyword?.trim() || "Einsatz"}
          </h2>
          <p className="text-sm text-muted-foreground">
            {info}
            {item.alarmDatetime
              ? ` · ${formatAlarmResponseDateTime(item.alarmDatetime)}`
              : ""}
          </p>
          <p className="text-sm text-muted-foreground">
            Antwort möglich bis {formatAlarmResponseTime(item.respondUntil)}.
          </p>
        </div>

        <ResponseCountBoxes counts={item.counts} />

        <div className="flex flex-wrap gap-2">
          {ANSWERS.map(({ answer, icon: Icon }) => (
            <Button
              key={answer}
              size="sm"
              variant={item.myAnswer === answer ? "default" : "outline"}
              aria-pressed={item.myAnswer === answer}
              disabled={pending}
              onClick={() => respondMutation.mutate(answer)}
            >
              {pending && respondMutation.variables === answer ? (
                <Loader2 className="animate-spin" />
              ) : (
                <Icon />
              )}
              {ALARM_RESPONSE_BUTTON_LABELS[answer]}
            </Button>
          ))}
        </div>

        {respondMutation.error instanceof Error ? (
          <p className="text-sm text-destructive" role="alert">
            {respondMutation.error.message}
          </p>
        ) : null}
      </CardContent>
    </Card>
  );
}

/**
 * Pinned on the dashboard while the caller has open response rounds (answered or not): the
 * counts and the three answers, so the answer can still be changed until the window ends.
 * Alarm-group members only, on-duty crew in the group included. Not a configurable widget.
 */
export function OpenResponseRoundsWidget() {
  const now = useNowTick(1000);
  const { data: items } = useQuery({
    queryKey: alarmResponseKeys.open,
    queryFn: () => fetchPendingAlarmResponses({ includeAnswered: true }),
    staleTime: 30_000,
  });

  const open = (items ?? []).filter(
    (item) => new Date(item.respondUntil).getTime() > now.getTime(),
  );
  if (open.length === 0) return null;

  return (
    <section className="space-y-4">
      {open.map((item) => (
        <OpenResponseRound key={item.alarmId} item={item} />
      ))}
    </section>
  );
}
