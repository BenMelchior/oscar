import { useState } from 'react';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { LayoutDashboard, Loader2, Siren } from 'lucide-react';

import { DashboardWidgetOrderList } from '@/components/DashboardWidgetOrderList';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { patchMyPreferences, type User } from '@/lib/auth';
import { canViewAlarms } from '@/lib/alarm-permissions';
import {
  defaultOverviewDashboardWidgets,
  DEFAULT_RECENT_INTERVENTIONS_HOURS,
  OVERVIEW_DASHBOARD_WIDGET_LABELS,
  RECENT_INTERVENTIONS_HOURS_MAX,
  RECENT_INTERVENTIONS_HOURS_MIN,
  type OverviewDashboardWidget,
  type OverviewDashboardWidgetId,
  setWidgetVisible,
} from '@/lib/overview-dashboard';

const PREFERENCES_MUTATION_KEY = ['me', 'preferences'] as const;

export function OverviewDashboardSettings({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const canReadCalendars = user.permissions.includes('calendars:read');
  const canReadAlarms = canViewAlarms(user.permissions);

  const widgets = user.overviewDashboardWidgets ?? defaultOverviewDashboardWidgets();
  const savedRecentHours = user.recentInterventionsHours ?? DEFAULT_RECENT_INTERVENTIONS_HOURS;
  // Raw text while editing (null = not edited), so the field can be cleared and retyped;
  // clamping happens on save.
  const [recentHoursInput, setRecentHoursInput] = useState<string | null>(null);

  const saveMutation = useMutation({
    mutationKey: PREFERENCES_MUTATION_KEY,
    mutationFn: patchMyPreferences,
    onSuccess: (updatedUser, variables) => {
      // A slower response from an earlier reorder must not overwrite a newer local order.
      if (queryClient.isMutating({ mutationKey: PREFERENCES_MUTATION_KEY }) <= 1) {
        queryClient.setQueryData(['me'], updatedUser);
      }
      if (variables.recentInterventionsHours !== undefined) {
        setRecentHoursInput(null);
        void queryClient.invalidateQueries({ queryKey: ['recent-interventions'] });
      }
    },
    onError: () => {
      void queryClient.invalidateQueries({ queryKey: ['me'] });
    },
  });

  const persistWidgets = (next: OverviewDashboardWidget[]) => {
    // Optimistic: the list and the dashboard read the order from the cached user.
    queryClient.setQueryData<User>(['me'], { ...user, overviewDashboardWidgets: next });
    saveMutation.mutate({ overviewDashboardWidgets: next });
  };

  const toggleVisible = (id: OverviewDashboardWidgetId, visible: boolean) => {
    persistWidgets(setWidgetVisible(widgets, id, visible));
  };

  const widgetDisabled = (id: OverviewDashboardWidgetId) =>
    (id === 'calendar' && !canReadCalendars) ||
    ((id === 'intervention_stats' || id === 'recent_interventions') && !canReadAlarms);

  const parsedRecentHours =
    recentHoursInput === null ? savedRecentHours : Number.parseInt(recentHoursInput, 10);
  const recentHoursValid =
    Number.isInteger(parsedRecentHours) &&
    parsedRecentHours >= RECENT_INTERVENTIONS_HOURS_MIN &&
    parsedRecentHours <= RECENT_INTERVENTIONS_HOURS_MAX;
  const recentHoursDirty = recentHoursValid && parsedRecentHours !== savedRecentHours;

  const saveRecentHours = () => {
    if (!recentHoursValid) return;
    saveMutation.mutate({ recentInterventionsHours: parsedRecentHours });
  };

  return (
    <div className="space-y-6">
      <Card className="border-border/70 shadow-sm">
        <CardHeader className="pb-4">
          <div className="flex items-center gap-2">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
              <LayoutDashboard className="h-4 w-4" />
            </div>
            <div>
              <CardTitle className="text-base">Module anzeigen</CardTitle>
              <CardDescription className="mt-1">
                Blende Bereiche auf der Übersicht ein oder aus. Kalender und Einsatzstatistik sind
                nur verfügbar, wenn du die entsprechenden Berechtigungen hast.
              </CardDescription>
            </div>
          </div>
        </CardHeader>
        <CardContent className="space-y-4">
          {widgets.map((widget) => {
            const disabled = widgetDisabled(widget.id);
            return (
              <div
                key={widget.id}
                className="flex items-center justify-between gap-4 rounded-lg border border-border/70 px-4 py-3"
              >
                <Label
                  htmlFor={`overview-widget-${widget.id}`}
                  className={disabled ? 'text-muted-foreground' : undefined}
                >
                  {OVERVIEW_DASHBOARD_WIDGET_LABELS[widget.id]}
                </Label>
                <Switch
                  id={`overview-widget-${widget.id}`}
                  checked={widget.visible}
                  disabled={disabled || saveMutation.isPending}
                  onCheckedChange={(checked) => toggleVisible(widget.id, checked)}
                />
              </div>
            );
          })}
        </CardContent>
      </Card>

      {canReadAlarms ? (
        <Card className="border-border/70 shadow-sm">
          <CardHeader className="pb-4">
            <div className="flex items-center gap-2">
              <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                <Siren className="h-4 w-4" />
              </div>
              <div>
                <CardTitle className="text-base">Letzte Einsätze</CardTitle>
                <CardDescription className="mt-1">
                  Zeigt Einsätze der letzten Stunden auf der Übersicht. Das Modul wird ausgeblendet,
                  wenn kein Einsatz im gewählten Zeitraum vorliegt.
                </CardDescription>
              </div>
            </div>
          </CardHeader>
          <CardContent className="space-y-4">
            <div>
              <Label htmlFor="recent-interventions-hours">Zeitraum in Stunden (1–48)</Label>
              <Input
                id="recent-interventions-hours"
                type="number"
                min={RECENT_INTERVENTIONS_HOURS_MIN}
                max={RECENT_INTERVENTIONS_HOURS_MAX}
                inputMode="numeric"
                className="mt-1 max-w-[8rem]"
                value={recentHoursInput ?? String(savedRecentHours)}
                aria-invalid={!recentHoursValid}
                onChange={(e) => setRecentHoursInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') saveRecentHours();
                }}
              />
              {!recentHoursValid ? (
                <p className="mt-1 text-sm text-destructive">
                  Bitte eine Zahl zwischen {RECENT_INTERVENTIONS_HOURS_MIN} und{' '}
                  {RECENT_INTERVENTIONS_HOURS_MAX} eingeben.
                </p>
              ) : null}
            </div>
            <Button
              type="button"
              disabled={!recentHoursDirty || saveMutation.isPending}
              onClick={saveRecentHours}
            >
              {saveMutation.isPending ? (
                <>
                  <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                  Speichern…
                </>
              ) : (
                'Speichern'
              )}
            </Button>
          </CardContent>
        </Card>
      ) : null}

      <Card className="border-border/70 shadow-sm">
        <CardHeader className="pb-4">
          <CardTitle className="text-base">Reihenfolge</CardTitle>
          <CardDescription>
            Ziehe an den Grifflinien, um die Reihenfolge auf der Übersicht zu ändern.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <DashboardWidgetOrderList widgets={widgets} onReorder={persistWidgets} />
        </CardContent>
      </Card>

      {saveMutation.isPending ? (
        <p className="flex items-center justify-center gap-2 text-sm text-muted-foreground">
          <Loader2 className="h-4 w-4 animate-spin" />
          Speichere…
        </p>
      ) : null}

      {saveMutation.isError ? (
        <Alert variant="destructive">
          {saveMutation.error instanceof Error
            ? saveMutation.error.message
            : 'Einstellungen konnten nicht gespeichert werden.'}
        </Alert>
      ) : null}
    </div>
  );
}
