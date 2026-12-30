import { useState } from "react";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AppLayout } from "@/components/AppLayout";
import { PageHeader } from "@/components/PageHeader";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  activityKeys,
  createActivity,
} from "@/lib/activities-api";
import {
  calendarKeys,
  fetchCalendarEvent,
  type CalendarEvent,
} from "@/lib/calendars-api";
import { ActivityForm } from "@/components/activities/ActivityForm";
import {
  buildActivityPayload,
  initialFormValues,
  type ActivityFormValues,
} from "@/lib/activity-form";
import {
  ACTIVITIES_LIST_SEARCH,
  type NewActivitySearch,
} from "@/lib/activities-search";
import { Loader2 } from "lucide-react";

function prefillFromEvent(event: CalendarEvent) {
  const summary = event.summary.trim();
  const description = (event.description ?? "").trim();
  return {
    start: new Date(event.startAt),
    end: new Date(event.endAt),
    description: description ? `${summary}\n\n${description}` : summary,
  };
}

export function NewActivityPage() {
  const search: NewActivitySearch = useSearch({ from: "/activities/new" });
  const fromCalendar = Boolean(search.calendarId && search.eventUid);

  const eventQuery = useQuery({
    queryKey: [
      ...calendarKeys.all,
      "event",
      search.calendarId,
      search.eventUid,
      search.occurrenceStart,
    ],
    queryFn: () =>
      fetchCalendarEvent(
        search.calendarId,
        search.eventUid,
        search.occurrenceStart || null,
      ),
    enabled: fromCalendar,
    staleTime: 60_000,
  });

  if (fromCalendar && eventQuery.isLoading) {
    return (
      <AppLayout>
        <div className="flex items-center justify-center py-16 text-muted-foreground">
          <Loader2 className="h-8 w-8 animate-spin" aria-hidden />
        </div>
      </AppLayout>
    );
  }

  return (
    <NewActivityForm
      key={eventQuery.data?.id ?? "blank"}
      event={eventQuery.data ?? null}
      eventError={
        eventQuery.error instanceof Error
          ? `Termin konnte nicht geladen werden: ${eventQuery.error.message}`
          : null
      }
      calendarId={fromCalendar ? search.calendarId : null}
      calendarEventUid={fromCalendar ? search.eventUid : null}
    />
  );
}

function NewActivityForm({
  event,
  eventError,
  calendarId,
  calendarEventUid,
}: {
  event: CalendarEvent | null;
  eventError: string | null;
  calendarId: string | null;
  calendarEventUid: string | null;
}) {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [values, setValues] = useState<ActivityFormValues>(() =>
    initialFormValues(null, event ? prefillFromEvent(event) : undefined),
  );

  const createMutation = useMutation({
    mutationFn: () => {
      const payload = buildActivityPayload(values);
      return createActivity({
        ...payload,
        calendarId: event ? calendarId : null,
        calendarEventUid: event ? calendarEventUid : null,
      });
    },
    onSuccess: (detail) => {
      queryClient.invalidateQueries({ queryKey: activityKeys.all });
      navigate({
        to: "/activities/$activityId",
        params: { activityId: detail.id },
      });
    },
  });

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Neue Aktivität"
          description={event ? `Aus dem Termin „${event.summary}“` : undefined}
          action={
            <Button variant="outline" asChild>
              <Link
                to="/activities"
                search={ACTIVITIES_LIST_SEARCH}
              >
                Zurück zur Liste
              </Link>
            </Button>
          }
        />
        {eventError ? <Alert variant="warning">{eventError}</Alert> : null}
        <Card>
          <CardContent className="p-5">
            <ActivityForm
              values={values}
              onChange={setValues}
              onSubmit={() => createMutation.mutate()}
              onCancel={() =>
                navigate({
                  to: "/activities",
                  search: ACTIVITIES_LIST_SEARCH,
                })
              }
              pending={createMutation.isPending}
              error={
                createMutation.error instanceof Error
                  ? createMutation.error.message
                  : null
              }
              submitLabel="Erstellen"
            />
          </CardContent>
        </Card>
      </div>
    </AppLayout>
  );
}
