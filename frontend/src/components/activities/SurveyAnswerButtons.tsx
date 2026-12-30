import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import {
  activityKeys,
  activityLabel,
  respondToActivitySurvey,
  type ParticipantState,
  type SurveyAnswer,
} from "@/lib/activities-api";
import { cn } from "@/lib/utils";
import { Check, X } from "lucide-react";

// Darker green/red than the success/destructive tokens so the labels keep ≥ 4.5:1 contrast;
// the chosen answer is filled, the other outlined.
const ANSWER_BUTTON = "text-sm font-semibold";
const PRESENT_BUTTON = {
  active: "bg-emerald-700 text-white hover:bg-emerald-800",
  idle: "border-emerald-700/50 text-emerald-700 hover:bg-emerald-50 hover:text-emerald-800 dark:border-emerald-400/50 dark:text-emerald-400 dark:hover:bg-emerald-400/10 dark:hover:text-emerald-300",
};
const EXCUSED_BUTTON = {
  active: "bg-red-700 text-white hover:bg-red-800",
  idle: "border-red-700/50 text-red-700 hover:bg-red-50 hover:text-red-800 dark:border-red-400/50 dark:text-red-400 dark:hover:bg-red-400/10 dark:hover:text-red-300",
};

/** Anmelden / Abmelden for an open survey. The filled button is the current answer. */
export function SurveyAnswerButtons({
  activity,
}: {
  activity: {
    id: string;
    categoryName: string;
    startAt: string;
    myState: ParticipantState | null;
  };
}) {
  const queryClient = useQueryClient();
  const [error, setError] = useState<string | null>(null);
  const respond = useMutation({
    mutationFn: (answer: SurveyAnswer) =>
      respondToActivitySurvey(activity.id, answer),
    onSuccess: () => {
      setError(null);
      queryClient.invalidateQueries({ queryKey: activityKeys.all });
    },
    onError: (err: Error) => setError(err.message),
  });
  const label = activityLabel(activity);

  return (
    <div className="flex shrink-0 flex-col gap-1 sm:items-end">
      <div className="flex items-center gap-2">
        <Button
          size="sm"
          variant={activity.myState === "present" ? "default" : "outline"}
          className={cn(
            ANSWER_BUTTON,
            activity.myState === "present"
              ? PRESENT_BUTTON.active
              : PRESENT_BUTTON.idle,
          )}
          aria-pressed={activity.myState === "present"}
          disabled={respond.isPending}
          onClick={() => respond.mutate("present")}
          aria-label={`Anmelden für ${label}`}
        >
          <Check className="h-4 w-4 sm:mr-2" />
          <span className="hidden sm:inline">Anmelden</span>
        </Button>
        <Button
          size="sm"
          variant={activity.myState === "excused" ? "default" : "outline"}
          className={cn(
            ANSWER_BUTTON,
            activity.myState === "excused"
              ? EXCUSED_BUTTON.active
              : EXCUSED_BUTTON.idle,
          )}
          aria-pressed={activity.myState === "excused"}
          disabled={respond.isPending}
          onClick={() => respond.mutate("excused")}
          aria-label={`Abmelden für ${label}`}
        >
          <X className="h-4 w-4 sm:mr-2" />
          <span className="hidden sm:inline">Abmelden</span>
        </Button>
      </div>
      {error ? (
        <p className="text-xs text-destructive" role="alert">
          {error}
        </p>
      ) : null}
    </div>
  );
}
