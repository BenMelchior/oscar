import { cn } from "@/lib/utils";
import {
  responseRate,
  type AlarmResponseCounts,
} from "@/lib/alarm-responses-api";

const BOXES: Array<{
  key: "coming" | "comingLater" | "notComing";
  label: string;
  className: string;
}> = [
  {
    key: "coming",
    label: "Kommen",
    className: "border-success/40 bg-success/10 text-emerald-800 dark:text-emerald-300",
  },
  {
    key: "comingLater",
    label: "Kommen später",
    className: "border-warning/50 bg-warning/10 text-amber-800 dark:text-amber-300",
  },
  {
    key: "notComing",
    label: "Kommen nicht",
    className: "border-destructive/40 bg-destructive/10 text-red-800 dark:text-red-300",
  },
];

/**
 * Three count boxes (coming / coming later / not coming) of a response round and, with
 * `showRate`, the share of eligible people who answered (on-duty crew counts as answered).
 */
export function ResponseCountBoxes({
  counts,
  showRate = false,
}: {
  counts: AlarmResponseCounts;
  showRate?: boolean;
}) {
  const rate = responseRate(counts);
  return (
    <div className="space-y-3">
      <div className="grid grid-cols-3 gap-2 sm:gap-3">
        {BOXES.map((box) => (
          <div
            key={box.key}
            className={cn(
              "rounded-xl border px-3 py-3 text-center",
              box.className,
            )}
          >
            <p className="text-3xl font-bold tabular-nums">{counts[box.key]}</p>
            <p className="text-xs font-medium sm:text-sm">{box.label}</p>
          </div>
        ))}
      </div>
      {showRate ? (
        <div className="space-y-1.5">
          <div
            className="h-2 overflow-hidden rounded-full bg-muted"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={rate.percent}
            aria-label="Rückmeldequote"
          >
            <div
              className="h-full rounded-full bg-primary transition-[width]"
              style={{ width: `${rate.percent}%` }}
            />
          </div>
          <p className="text-sm tabular-nums text-muted-foreground">
            {rate.answered} / {rate.eligible} Rückmeldungen · {rate.percent} %
          </p>
        </div>
      ) : null}
    </div>
  );
}
