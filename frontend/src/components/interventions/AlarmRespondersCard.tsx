import { ResponseCountBoxes } from "@/components/interventions/ResponseCountBoxes";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";
import {
  formatAlarmResponseTime,
  RESPONDENT_ROLE_LABELS,
  type AlarmResponder,
  type AlarmResponsesSummary,
} from "@/lib/alarm-responses-api";

/** A responder as listed: the kiosk gets them without user id and handle. */
type ListedResponder = Pick<AlarmResponder, "displayName" | "role" | "respondedAt"> &
  Partial<Pick<AlarmResponder, "userId" | "handle">>;

export function ResponderList({
  title,
  items,
}: {
  title: string;
  items: ListedResponder[];
}) {
  return (
    <div className="space-y-2">
      <h3 className="text-sm font-medium text-foreground">
        {title} ({items.length})
      </h3>
      {items.length === 0 ? (
        <p className="text-sm text-muted-foreground">Niemand.</p>
      ) : (
        <ul className="divide-y divide-border/60">
          {items.map((r, index) => (
            <li
              key={r.userId ?? `${index}-${r.displayName}`}
              className="flex flex-wrap items-center gap-2 py-1.5"
            >
              <span className="font-medium">{r.displayName}</span>
              {r.handle ? (
                <span className="text-xs text-muted-foreground">{r.handle}</span>
              ) : null}
              <Badge
                variant={r.role === "on_duty" ? "outline" : "info"}
                className="ml-auto"
              >
                {RESPONDENT_ROLE_LABELS[r.role]}
              </Badge>
              {r.respondedAt ? (
                <span className="text-xs text-muted-foreground">
                  {formatAlarmResponseTime(r.respondedAt)}
                </span>
              ) : null}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/**
 * "Rückmeldungen" of an alarm that had a response round: the counts with the response rate, then
 * who is coming (crew automatically, backup members by answer), coming later and not coming, by
 * name. The page loads the summary (it decides on `hasRound`); it refreshes live via
 * `alarmResponseUpdated`.
 */
export function AlarmRespondersCard({
  summary,
}: {
  summary: AlarmResponsesSummary;
}) {
  return (
    <Card>
      <CardContent className="space-y-4 px-6 py-5">
        <div className="flex flex-wrap items-center gap-2.5">
          <h2 className="text-lg font-semibold text-foreground">
            Rückmeldungen
          </h2>
          <Badge
            variant={summary.isOpen ? "success" : "outline"}
            className="text-sm"
          >
            {summary.isOpen ? "Offen" : "Frist abgelaufen"}
          </Badge>
        </div>

        <ResponseCountBoxes counts={summary.counts} showRate />

        {summary.backupRequestedAt ? (
          <p className="text-sm text-muted-foreground">
            Verstärkung angefordert
            {summary.backupGroupName ? `: ${summary.backupGroupName}` : ""} um{" "}
            {formatAlarmResponseTime(summary.backupRequestedAt)}
          </p>
        ) : null}
        <ResponderList title="Kommen" items={summary.coming} />
        <ResponderList title="Kommen später" items={summary.comingLater} />
        <ResponderList title="Kommen nicht" items={summary.notComing} />
      </CardContent>
    </Card>
  );
}
