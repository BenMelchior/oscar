import { useEffect, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Calendar, Loader2 } from 'lucide-react';

import { OverviewDashboardSettings } from '@/components/OverviewDashboardSettings';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import {
  fetchMe,
  updateMyOverviewCalendarPreferences,
  type OverviewCalendarWindowMode,
} from '@/lib/auth';

export function UserOverviewSettingsPage() {
  const queryClient = useQueryClient();
  const { data: user, isLoading } = useQuery({ queryKey: ['me'], queryFn: fetchMe });
  const canReadCalendars = user?.permissions?.includes('calendars:read') ?? false;

  const [calendarWindowMode, setCalendarWindowMode] = useState<OverviewCalendarWindowMode>('days');
  const [calendarWindowDays, setCalendarWindowDays] = useState(7);
  const [calendarWindowEvents, setCalendarWindowEvents] = useState(20);

  useEffect(() => {
    if (!user) return;
    setCalendarWindowMode(user.overviewCalendarWindowMode ?? 'days');
    setCalendarWindowDays(user.overviewCalendarWindowDays ?? 7);
    setCalendarWindowEvents(user.overviewCalendarWindowEvents ?? 20);
  }, [
    user?.overviewCalendarWindowMode,
    user?.overviewCalendarWindowDays,
    user?.overviewCalendarWindowEvents,
    user,
  ]);

  const calendarPrefsMutation = useMutation({
    mutationFn: updateMyOverviewCalendarPreferences,
    onSuccess: (updatedUser) => {
      queryClient.setQueryData(['me'], updatedUser);
      queryClient.invalidateQueries({ queryKey: ['overview-calendars'] });
    },
  });

  const calendarPrefsDirty =
    user &&
    (calendarWindowMode !== user.overviewCalendarWindowMode ||
      calendarWindowDays !== user.overviewCalendarWindowDays ||
      calendarWindowEvents !== user.overviewCalendarWindowEvents);

  if (isLoading || !user) {
    return (
      <Card>
        <CardContent className="flex items-center justify-center py-16">
          <Loader2 className="h-6 w-6 animate-spin text-muted-foreground" aria-label="Laden" />
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="space-y-8">
      <div>
        <h2 className="text-lg font-semibold tracking-tight">Übersicht</h2>
        <p className="mt-1 text-sm text-muted-foreground">
          Passe Module, Reihenfolge und Kalender auf der Startseite an.
        </p>
      </div>

      <OverviewDashboardSettings user={user} />

      {canReadCalendars ? (
        <Card className="border-border/70 shadow-sm">
          <CardHeader className="pb-4">
            <div className="flex items-center gap-2">
              <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                <Calendar className="h-4 w-4" />
              </div>
              <CardTitle className="text-base">Kalender</CardTitle>
            </div>
          </CardHeader>
          <CardContent className="space-y-4">
            <p className="text-sm text-muted-foreground">
              Steuert den Kalender auf der Startseite. Es werden die vom Administrator hinterlegten
              Kalenderquellen angezeigt.
            </p>
            <div>
              <Label>Anzeige</Label>
              <div className="mt-2 inline-flex rounded-lg border border-border p-1">
                <Button
                  type="button"
                  variant={calendarWindowMode === 'days' ? 'default' : 'ghost'}
                  size="sm"
                  onClick={() => setCalendarWindowMode('days')}
                >
                  Nächste Tage
                </Button>
                <Button
                  type="button"
                  variant={calendarWindowMode === 'events' ? 'default' : 'ghost'}
                  size="sm"
                  onClick={() => setCalendarWindowMode('events')}
                >
                  Nächste Ereignisse
                </Button>
              </div>
            </div>
            {calendarWindowMode === 'days' ? (
              <div>
                <Label htmlFor="overview-cal-days">Anzahl Tage (1–30)</Label>
                <Input
                  id="overview-cal-days"
                  type="number"
                  min={1}
                  max={30}
                  className="mt-1 max-w-[8rem]"
                  value={calendarWindowDays}
                  onChange={(e) => setCalendarWindowDays(Number(e.target.value) || 7)}
                />
              </div>
            ) : (
              <div>
                <Label htmlFor="overview-cal-events">Anzahl Ereignisse (1–100)</Label>
                <Input
                  id="overview-cal-events"
                  type="number"
                  min={1}
                  max={100}
                  className="mt-1 max-w-[8rem]"
                  value={calendarWindowEvents}
                  onChange={(e) => setCalendarWindowEvents(Number(e.target.value) || 20)}
                />
              </div>
            )}
            <Button
              type="button"
              disabled={!calendarPrefsDirty || calendarPrefsMutation.isPending}
              onClick={() =>
                calendarPrefsMutation.mutate({
                  overviewCalendarWindowMode: calendarWindowMode,
                  overviewCalendarWindowDays: calendarWindowDays,
                  overviewCalendarWindowEvents: calendarWindowEvents,
                })
              }
            >
              {calendarPrefsMutation.isPending ? (
                <>
                  <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                  Speichern…
                </>
              ) : (
                'Speichern'
              )}
            </Button>
            {calendarPrefsMutation.isError && (
              <Alert variant="destructive">
                {calendarPrefsMutation.error instanceof Error
                  ? calendarPrefsMutation.error.message
                  : 'Einstellungen konnten nicht gespeichert werden.'}
              </Alert>
            )}
            {calendarPrefsMutation.isSuccess && !calendarPrefsDirty && (
              <Alert variant="success">Kalender-Einstellungen gespeichert.</Alert>
            )}
          </CardContent>
        </Card>
      ) : null}
    </div>
  );
}
