import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  activityKeys,
  closeActivitySurvey,
  formatActivityDateTime,
  openActivitySurvey,
  type ActivityDetail,
} from "@/lib/activities-api";
import { SurveyStateBadge } from "@/components/activities/ActivityBadges";
import { Loader2, Send, X } from "lucide-react";

/** Survey block on the detail page: state, deadline and the manager's start/close controls. */
export function SurveyCard({
  activity,
  canManage,
}: {
  activity: ActivityDetail;
  canManage: boolean;
}) {
  const queryClient = useQueryClient();
  const invalidate = () =>
    queryClient.invalidateQueries({ queryKey: activityKeys.all });

  const openMutation = useMutation({
    mutationFn: () => openActivitySurvey(activity.id),
    onSuccess: invalidate,
  });
  const closeMutation = useMutation({
    mutationFn: () => closeActivitySurvey(activity.id),
    onSuccess: invalidate,
  });

  const isClosedActivity = activity.closedAt !== null;
  const isOpen = activity.surveyState === "open";
  const closesAt = activity.surveyClosesAt
    ? formatActivityDateTime(activity.surveyClosesAt)
    : null;
  const error = openMutation.error ?? closeMutation.error;
  const pending = openMutation.isPending || closeMutation.isPending;

  return (
    <Card>
      <CardContent className="space-y-4 p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <h2 className="text-lg font-semibold">Umfrage</h2>
            <SurveyStateBadge state={activity.surveyState} />
          </div>
          {canManage && !isClosedActivity ? (
            <div className="flex gap-2">
              {isOpen ? (
                <Button
                  variant="outline"
                  size="sm"
                  disabled={pending}
                  onClick={() => closeMutation.mutate()}
                >
                  {closeMutation.isPending ? (
                    <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                  ) : (
                    <X className="mr-2 h-4 w-4" />
                  )}
                  Umfrage beenden
                </Button>
              ) : (
                <Button
                  size="sm"
                  disabled={pending}
                  onClick={() => openMutation.mutate()}
                >
                  {openMutation.isPending ? (
                    <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                  ) : (
                    <Send className="mr-2 h-4 w-4" />
                  )}
                  {activity.surveyState === "closed"
                    ? "Umfrage erneut starten"
                    : "Umfrage starten"}
                </Button>
              )}
            </div>
          ) : null}
        </div>

        <div className="space-y-1 text-sm text-muted-foreground">
          {activity.surveyState === "not_started" ? (
            <p>
              {activity.surveyOpensAt
                ? `Die Umfrage startet automatisch am ${formatActivityDateTime(activity.surveyOpensAt)}.`
                : "Die Umfrage wurde noch nicht gestartet."}
            </p>
          ) : null}
          {isOpen && closesAt ? <p>Antwort möglich bis {closesAt}.</p> : null}
          {activity.surveyState === "closed" ? (
            <p>
              Die Umfrage ist beendet
              {activity.surveyClosedAt
                ? ` (${formatActivityDateTime(activity.surveyClosedAt)})`
                : ""}
              .
            </p>
          ) : null}
        </div>

        {error instanceof Error ? (
          <p className="text-sm text-destructive" role="alert">
            {error.message}
          </p>
        ) : null}
      </CardContent>
    </Card>
  );
}
