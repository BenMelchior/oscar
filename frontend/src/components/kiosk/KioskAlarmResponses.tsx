import { ResponderList } from "@/components/interventions/AlarmRespondersCard";
import { ResponseCountBoxes } from "@/components/interventions/ResponseCountBoxes";
import { Badge } from "@/components/ui/badge";
import { formatAlarmResponseTime } from "@/lib/alarm-responses-api";
import type { KioskAlarmResponses as KioskAlarmResponsesData } from "@/lib/api";

/**
 * Rückmeldungen of the active alarm on the kiosk: the counts, then who is coming and coming
 * later by name. "Kommen nicht" is a count only. Refreshed by the kiosk alarm poll.
 */
export function KioskAlarmResponses({
  responses,
}: {
  responses: KioskAlarmResponsesData;
}) {
  return (
    <section className="space-y-3 rounded-xl border-2 border-border bg-card p-4 shadow-md">
      <div className="flex flex-wrap items-center gap-2.5">
        <h2
          className="font-semibold text-foreground"
          style={{ fontSize: "clamp(1.1rem, 2vw, 1.5rem)" }}
        >
          Rückmeldungen
        </h2>
        <Badge
          variant={responses.isOpen ? "success" : "outline"}
          className="text-sm"
        >
          {responses.isOpen ? "Offen" : "Frist abgelaufen"}
        </Badge>
      </div>

      <ResponseCountBoxes counts={responses.counts} />

      {responses.backupRequestedAt ? (
        <p className="text-sm text-muted-foreground">
          Verstärkung angefordert
          {responses.backupGroupName ? `: ${responses.backupGroupName}` : ""} um{" "}
          {formatAlarmResponseTime(responses.backupRequestedAt)}
        </p>
      ) : null}

      <div className="grid gap-4 sm:grid-cols-2">
        <ResponderList title="Kommen" items={responses.coming} />
        <ResponderList title="Kommen später" items={responses.comingLater} />
      </div>
    </section>
  );
}
