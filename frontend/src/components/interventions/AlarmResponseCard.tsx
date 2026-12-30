import { useQuery } from "@tanstack/react-query";

import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";
import {
  ALARM_RESPONSE_ANSWER_LABELS,
  alarmResponseKeys,
  fetchMyAlarmResponse,
  formatAlarmResponseDateTime,
  type AlarmResponseAnswer,
} from "@/lib/alarm-responses-api";

type BadgeVariant = "success" | "warning" | "destructive" | "outline";

function answerVariant(answer: AlarmResponseAnswer | null): BadgeVariant {
  switch (answer) {
    case "coming":
      return "success";
    case "coming_later":
      return "warning";
    case "not_coming":
      return "destructive";
    case null:
      return "outline";
  }
}

/**
 * "Meine Rückmeldung": the backup member's own answer, read-only. Answering happens in the
 * overlay and, while the round is open, in the dashboard box. Renders nothing when the caller is
 * not an eligible backup member (the `me` endpoint answers 403).
 */
export function AlarmResponseCard({ alarmId }: { alarmId: string }) {
  const { data: context } = useQuery({
    queryKey: alarmResponseKeys.mine(alarmId),
    queryFn: () => fetchMyAlarmResponse(alarmId),
    enabled: alarmId.length > 0,
    staleTime: 30_000,
  });

  if (!context) return null;

  const { alarm, isOpen, myAnswer, respondedAt } = context;

  return (
    <Card>
      <CardContent className="space-y-3 p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-lg font-semibold">Meine Rückmeldung</h2>
          <Badge variant={answerVariant(myAnswer)}>
            {myAnswer
              ? ALARM_RESPONSE_ANSWER_LABELS[myAnswer]
              : "Keine Antwort"}
          </Badge>
        </div>
        <div className="space-y-1 text-sm text-muted-foreground">
          {respondedAt ? (
            <p>Geantwortet {formatAlarmResponseDateTime(respondedAt)}.</p>
          ) : null}
          {isOpen ? (
            <p>
              Ändern über das Dashboard, solange die Rückmeldung offen ist
              (bis {formatAlarmResponseDateTime(alarm.respondUntil)}).
            </p>
          ) : (
            <p>Rückmeldefrist abgelaufen.</p>
          )}
        </div>
      </CardContent>
    </Card>
  );
}
