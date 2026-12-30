import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Check, Clock, Loader2, Siren, X } from "lucide-react";

import { cn } from "@/lib/utils";
import { useNowTick } from "@/lib/roster-time";
import {
  ALARM_RESPONSE_BUTTON_LABELS,
  AlarmResponseError,
  alarmResponseKeys,
  applyAlarmResponse,
  fetchPendingAlarmResponses,
  formatAlarmResponseDateTime,
  submitAlarmResponse,
  type AlarmResponseAnswer,
  type PendingAlarmResponse,
} from "@/lib/alarm-responses-api";

const ANSWERS: Array<{
  answer: AlarmResponseAnswer;
  icon: typeof Check;
  className: string;
}> = [
  {
    answer: "coming",
    icon: Check,
    className: "bg-success text-success-foreground hover:bg-success/90",
  },
  {
    answer: "coming_later",
    icon: Clock,
    className: "bg-warning text-warning-foreground hover:bg-warning/90",
  },
  {
    answer: "not_coming",
    icon: X,
    className:
      "bg-destructive text-destructive-foreground hover:bg-destructive/90",
  },
];

/** How long the "window closed" notice stays up before the round is dropped. */
const CLOSED_NOTICE_MS = 2500;

/** "4:07" until `until`; never negative. */
function formatCountdown(until: string, now: Date): string {
  const seconds = Math.max(
    0,
    Math.floor((new Date(until).getTime() - now.getTime()) / 1000),
  );
  const minutes = Math.floor(seconds / 60);
  return `${minutes}:${String(seconds % 60).padStart(2, "0")}`;
}

/**
 * Forces an answer to an open response round: a full-screen layer over every page with no way
 * to dismiss it other than answering (or the window running out). Rounds are handled one at a
 * time, newest first (the list order). "Coming" / "coming later" open the intervention, which
 * the answer now grants access to; "not coming" goes to the dashboard.
 */
export function AlarmResponseOverlay() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const now = useNowTick(1000);
  // Rounds whose window turned out closed (409) while answering; dropped after the notice.
  const [closedIds, setClosedIds] = useState<ReadonlySet<string>>(new Set());
  const [closedNotice, setClosedNotice] = useState<string | null>(null);

  const { data: items } = useQuery({
    queryKey: alarmResponseKeys.open,
    queryFn: () => fetchPendingAlarmResponses({ includeAnswered: true }),
    staleTime: 30_000,
  });

  const respondMutation = useMutation({
    mutationFn: ({
      alarmId,
      answer,
    }: {
      alarmId: string;
      answer: AlarmResponseAnswer;
    }) => submitAlarmResponse(alarmId, answer),
    onSuccess: (context, { alarmId, answer }) => {
      applyAlarmResponse(queryClient, context);
      if (answer === "not_coming") {
        void navigate({ to: "/" });
      } else {
        void navigate({
          to: "/interventionlist/$alarmId",
          params: { alarmId },
        });
      }
    },
    onError: (error, { alarmId }) => {
      if (error instanceof AlarmResponseError && error.status === 409) {
        setClosedNotice(alarmId);
        window.setTimeout(() => {
          setClosedIds((prev) => new Set(prev).add(alarmId));
          setClosedNotice(null);
          respondMutation.reset();
          void queryClient.invalidateQueries({
            queryKey: alarmResponseKeys.all,
          });
        }, CLOSED_NOTICE_MS);
      }
    },
  });

  const current: PendingAlarmResponse | undefined = items?.find(
    (item) =>
      item.myAnswer == null &&
      !closedIds.has(item.alarmId) &&
      (closedNotice === item.alarmId ||
        new Date(item.respondUntil).getTime() > now.getTime()),
  );
  if (!current) return null;

  const pending = respondMutation.isPending;
  const showsClosedNotice = closedNotice === current.alarmId;
  const error =
    respondMutation.error instanceof Error &&
    respondMutation.variables?.alarmId === current.alarmId
      ? respondMutation.error
      : null;
  const subtitle = [current.unitName, current.incidentNumber]
    .filter((part): part is string => !!part)
    .join(" · ");

  return (
    <div
      className="fixed inset-0 z-[60] flex flex-col bg-background/98 backdrop-blur-sm"
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="alarm-response-overlay-title"
    >
      <div className="mx-auto flex w-full max-w-xl flex-1 flex-col justify-center gap-8 px-4 py-8">
        <header className="space-y-3 text-center">
          <div className="mx-auto flex h-16 w-16 items-center justify-center rounded-2xl bg-destructive text-destructive-foreground">
            <Siren className="h-8 w-8" aria-hidden />
          </div>
          <p className="text-sm font-medium uppercase tracking-wide text-muted-foreground">
            Rückmeldung angefordert
          </p>
          <h1
            id="alarm-response-overlay-title"
            className="text-3xl font-bold tracking-tight sm:text-4xl"
          >
            {current.keyword?.trim() || "Einsatz"}
          </h1>
          {subtitle ? (
            <p className="text-base text-muted-foreground">{subtitle}</p>
          ) : null}
          {current.alarmDatetime ? (
            <p className="text-sm text-muted-foreground">
              Alarm: {formatAlarmResponseDateTime(current.alarmDatetime)}
            </p>
          ) : null}
          <p className="text-lg font-semibold tabular-nums">
            Noch {formatCountdown(current.respondUntil, now)} Min.
          </p>
        </header>

        <div className="grid gap-3">
          {ANSWERS.map(({ answer, icon: Icon, className }) => (
            <button
              key={answer}
              type="button"
              disabled={pending || showsClosedNotice}
              onClick={() =>
                respondMutation.mutate({ alarmId: current.alarmId, answer })
              }
              className={cn(
                "flex h-20 items-center justify-center gap-3 rounded-2xl text-2xl font-semibold shadow-sm transition-all active:scale-[0.98] disabled:opacity-60",
                className,
              )}
            >
              {pending && respondMutation.variables?.answer === answer ? (
                <Loader2 className="h-7 w-7 animate-spin" aria-hidden />
              ) : (
                <Icon className="h-7 w-7" aria-hidden />
              )}
              {ALARM_RESPONSE_BUTTON_LABELS[answer]}
            </button>
          ))}
        </div>

        {error ? (
          <p
            className="text-center text-sm font-medium text-destructive"
            role="alert"
          >
            {error.message}
          </p>
        ) : null}
      </div>
    </div>
  );
}
