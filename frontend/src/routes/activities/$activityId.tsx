import { useState } from "react";
import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AppLayout } from "@/components/AppLayout";
import { PageHeader } from "@/components/PageHeader";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { fetchMe } from "@/lib/auth";
import {
  activityKeys,
  activityLabel,
  closeActivity,
  deleteActivity,
  fetchActivity,
  formatActivityDateTime,
  reopenActivity,
  updateActivity,
  type ActivityDetail,
} from "@/lib/activities-api";
import { canManageActivities } from "@/lib/activity-permissions";
import { ActivityForm } from "@/components/activities/ActivityForm";
import {
  buildActivityPayload,
  initialFormValues,
  type ActivityFormValues,
} from "@/lib/activity-form";
import { ACTIVITIES_LIST_SEARCH } from "@/lib/activities-search";
import {
  ActivityClosedBadge,
  SurveyStateBadge,
} from "@/components/activities/ActivityBadges";
import { SurveyCard } from "@/components/activities/SurveyCard";
import { ParticipantTable } from "@/components/activities/ParticipantTable";
import { Loader2, Lock, LockOpen, Pencil, Trash2 } from "lucide-react";

export function ActivityDetailPage() {
  const { activityId } = useParams({ from: "/activities/$activityId" });
  const { data: user } = useQuery({
    queryKey: ["me"],
    queryFn: fetchMe,
    staleTime: 60_000,
  });
  const canManage = canManageActivities(user?.permissions);

  const detailQuery = useQuery({
    queryKey: activityKeys.detail(activityId),
    queryFn: () => fetchActivity(activityId),
    enabled: !!user,
    staleTime: 15_000,
    retry: false,
  });

  if (detailQuery.isLoading || (!detailQuery.data && !detailQuery.isError)) {
    return (
      <AppLayout>
        <div className="flex items-center justify-center py-16 text-muted-foreground">
          <Loader2 className="h-8 w-8 animate-spin" aria-hidden />
        </div>
      </AppLayout>
    );
  }

  if (detailQuery.isError || !detailQuery.data) {
    return (
      <AppLayout>
        <div className="space-y-4">
          <PageHeader title="Aktivität" />
          <p className="text-muted-foreground">
            {detailQuery.error instanceof Error
              ? detailQuery.error.message
              : "Aktivität nicht gefunden."}
          </p>
          <Button variant="outline" asChild>
            <Link to="/activities" search={ACTIVITIES_LIST_SEARCH}>
              Zurück zur Liste
            </Link>
          </Button>
        </div>
      </AppLayout>
    );
  }

  return (
    <ActivityDetailContent activity={detailQuery.data} canManage={canManage} />
  );
}

function ActivityDetailContent({
  activity,
  canManage,
}: {
  activity: ActivityDetail;
  canManage: boolean;
}) {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [editing, setEditing] = useState(false);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const invalidate = () =>
    queryClient.invalidateQueries({ queryKey: activityKeys.all });

  const closeMutation = useMutation({
    mutationFn: () => closeActivity(activity.id),
    onSuccess: invalidate,
  });
  const reopenMutation = useMutation({
    mutationFn: () => reopenActivity(activity.id),
    onSuccess: invalidate,
  });
  const deleteMutation = useMutation({
    mutationFn: () => deleteActivity(activity.id),
    onSuccess: () => {
      invalidate();
      navigate({ to: "/activities", search: ACTIVITIES_LIST_SEARCH });
    },
  });

  const isClosed = activity.closedAt !== null;
  const lifecycleError = closeMutation.error ?? reopenMutation.error;

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title={activityLabel(activity)}
          description={activity.groupName}
          action={
            <div className="flex flex-wrap gap-2">
              <Button variant="outline" asChild>
                <Link to="/activities" search={ACTIVITIES_LIST_SEARCH}>
                  Zurück
                </Link>
              </Button>
              {canManage && !isClosed ? (
                <Button variant="outline" onClick={() => setEditing(true)}>
                  <Pencil className="mr-2 h-4 w-4" />
                  Bearbeiten
                </Button>
              ) : null}
              {canManage ? (
                isClosed ? (
                  <Button
                    variant="outline"
                    disabled={reopenMutation.isPending}
                    onClick={() => reopenMutation.mutate()}
                  >
                    {reopenMutation.isPending ? (
                      <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                    ) : (
                      <LockOpen className="mr-2 h-4 w-4" />
                    )}
                    Wieder öffnen
                  </Button>
                ) : (
                  <Button
                    variant="outline"
                    disabled={closeMutation.isPending}
                    title="Erst nach dem Ende der Aktivität möglich"
                    onClick={() => closeMutation.mutate()}
                  >
                    {closeMutation.isPending ? (
                      <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                    ) : (
                      <Lock className="mr-2 h-4 w-4" />
                    )}
                    Abschließen
                  </Button>
                )
              ) : null}
              {canManage ? (
                <Button
                  variant="ghost"
                  className="text-destructive"
                  onClick={() => setDeleteOpen(true)}
                >
                  <Trash2 className="mr-2 h-4 w-4" />
                  Löschen
                </Button>
              ) : null}
            </div>
          }
        />

        {lifecycleError instanceof Error ? (
          <p className="text-sm text-destructive" role="alert">
            {lifecycleError.message}
          </p>
        ) : null}

        <Card>
          <CardContent className="space-y-3 p-5">
            <div className="flex flex-wrap items-center gap-2">
              <ActivityClosedBadge closedAt={activity.closedAt} />
              <SurveyStateBadge state={activity.surveyState} />
            </div>
            <dl className="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-2">
              <div>
                <dt className="text-muted-foreground">Beginn</dt>
                <dd className="font-medium">
                  {formatActivityDateTime(activity.startAt)}
                </dd>
              </div>
              <div>
                <dt className="text-muted-foreground">Ende</dt>
                <dd className="font-medium">
                  {formatActivityDateTime(activity.endAt)}
                </dd>
              </div>
              <div>
                <dt className="text-muted-foreground">Gruppe</dt>
                <dd className="font-medium">{activity.groupName}</dd>
              </div>
              <div>
                <dt className="text-muted-foreground">Kategorie</dt>
                <dd className="font-medium">{activity.categoryName}</dd>
              </div>
              {activity.createdByName ? (
                <div>
                  <dt className="text-muted-foreground">Erstellt von</dt>
                  <dd className="font-medium">{activity.createdByName}</dd>
                </div>
              ) : null}
              {activity.closedAt ? (
                <div>
                  <dt className="text-muted-foreground">Abgeschlossen</dt>
                  <dd className="font-medium">
                    {formatActivityDateTime(activity.closedAt)}
                    {activity.closedByName
                      ? ` von ${activity.closedByName}`
                      : ""}
                  </dd>
                </div>
              ) : null}
            </dl>
            {activity.description ? (
              <div className="text-sm">
                <div className="text-muted-foreground">Beschreibung</div>
                <p className="whitespace-pre-line font-medium">
                  {activity.description}
                </p>
              </div>
            ) : null}
          </CardContent>
        </Card>

        <SurveyCard activity={activity} canManage={canManage} />

        {activity.participants !== null ? (
          <ParticipantTable activity={activity} canManage={canManage} />
        ) : null}

        {editing ? (
          <EditActivityDialog
            activity={activity}
            onClose={() => setEditing(false)}
          />
        ) : null}

        <Dialog open={deleteOpen} onOpenChange={setDeleteOpen}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Aktivität löschen</DialogTitle>
              <DialogDescription>
                Soll „{activityLabel(activity)}“ mit allen Anwesenheiten
                gelöscht werden? Diese Aktion kann nicht rückgängig gemacht
                werden.
              </DialogDescription>
            </DialogHeader>
            {deleteMutation.error instanceof Error ? (
              <p className="text-sm text-destructive" role="alert">
                {deleteMutation.error.message}
              </p>
            ) : null}
            <DialogFooter>
              <Button variant="outline" onClick={() => setDeleteOpen(false)}>
                Abbrechen
              </Button>
              <Button
                variant="destructive"
                disabled={deleteMutation.isPending}
                onClick={() => deleteMutation.mutate()}
              >
                {deleteMutation.isPending ? (
                  <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                ) : null}
                Löschen
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      </div>
    </AppLayout>
  );
}

function EditActivityDialog({
  activity,
  onClose,
}: {
  activity: ActivityDetail;
  onClose: () => void;
}) {
  const queryClient = useQueryClient();
  const [values, setValues] = useState<ActivityFormValues>(() =>
    initialFormValues(activity),
  );

  const updateMutation = useMutation({
    mutationFn: () => {
      const payload = buildActivityPayload(values);
      return updateActivity(activity.id, {
        categoryId: payload.categoryId,
        groupId: payload.groupId,
        description: payload.description ?? null,
        startAt: payload.startAt,
        endAt: payload.endAt,
        ...(activity.surveyState === "not_started"
          ? { surveyOpensAt: payload.surveyOpensAt ?? null }
          : {}),
      });
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: activityKeys.all });
      onClose();
    },
  });

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="max-w-2xl">
        <DialogHeader>
          <DialogTitle>Aktivität bearbeiten</DialogTitle>
        </DialogHeader>
        <ActivityForm
          values={values}
          onChange={setValues}
          onSubmit={() => updateMutation.mutate()}
          onCancel={onClose}
          pending={updateMutation.isPending}
          error={
            updateMutation.error instanceof Error
              ? updateMutation.error.message
              : null
          }
          submitLabel="Speichern"
          surveyState={activity.surveyState}
        />
      </DialogContent>
    </Dialog>
  );
}
