import { Link } from "@tanstack/react-router";
import { Alert } from "@/components/ui/alert";
import { Card, CardContent } from "@/components/ui/card";
import {
  formatActivityDateTime,
  formatActivityTime,
  type OpenSurveyItem,
} from "@/lib/activities-api";
import { useOpenSurveys } from "@/lib/activity-survey-count";
import { SurveyAnswerButtons } from "@/components/activities/SurveyAnswerButtons";
import { CalendarClock, Users } from "lucide-react";

/** Dashboard widget: open attendance surveys of the signed-in user's groups. */
export function OpenSurveysWidget({ enabled = true }: { enabled?: boolean }) {
  const { surveys, isLoading, error } = useOpenSurveys(enabled);

  if (isLoading || (!error && surveys.length === 0)) return null;

  return (
    <section className="min-w-0">
      <h2 className="mb-4 text-lg font-semibold">Offene Umfragen</h2>
      {error ? (
        <Card>
          <CardContent className="px-5 py-4">
            <Alert variant="destructive">
              {error instanceof Error
                ? error.message
                : "Umfragen konnten nicht geladen werden"}
            </Alert>
          </CardContent>
        </Card>
      ) : (
        <Card className="overflow-hidden">
          <CardContent className="divide-y p-0">
            {surveys.map((survey) => (
              <OpenSurveyRow key={survey.id} survey={survey} />
            ))}
          </CardContent>
        </Card>
      )}
    </section>
  );
}

/** "Fr, 23.10.2026 19:00 – 21:00", or both full timestamps when the activity spans days. */
function activityTimeRange(startAt: string, endAt: string): string {
  const sameDay =
    new Date(startAt).toDateString() === new Date(endAt).toDateString();
  return `${formatActivityDateTime(startAt)} – ${
    sameDay ? formatActivityTime(endAt) : formatActivityDateTime(endAt)
  }`;
}

function OpenSurveyRow({ survey }: { survey: OpenSurveyItem }) {
  return (
    <div className="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-center sm:justify-between">
      <div className="min-w-0 space-y-1.5">
        <Link
          to="/activities/$activityId"
          params={{ activityId: survey.id }}
          className="font-semibold hover:underline"
        >
          {survey.categoryName}
        </Link>
        <div className="space-y-1 text-sm text-muted-foreground">
          <p className="flex items-center gap-2">
            <CalendarClock className="h-4 w-4 shrink-0" />
            {activityTimeRange(survey.startAt, survey.endAt)}
          </p>
          <p className="flex items-center gap-2">
            <Users className="h-4 w-4 shrink-0" />
            <span className="truncate">{survey.groupName}</span>
          </p>
        </div>
      </div>
      <SurveyAnswerButtons activity={survey} />
    </div>
  );
}
