import { useEffect, useState } from 'react';
import { useMutation, useQuery } from '@tanstack/react-query';
import { Loader2, Monitor, Smartphone } from 'lucide-react';

import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Switch } from '@/components/ui/switch';
import {
  fetchInterventionNotificationSettings,
  fetchMe,
  updateInterventionNotificationSettings,
  type UnitInterventionNotificationSubscription,
} from '@/lib/auth';

type EditableSubscription = UnitInterventionNotificationSubscription;

function ChannelHeader({
  icon: Icon,
  label,
  shortLabel,
}: {
  icon: typeof Smartphone;
  label: string;
  shortLabel: string;
}) {
  return (
    <th className="px-4 py-3 text-center font-medium text-muted-foreground">
      <span className="inline-flex items-center justify-center gap-1.5">
        <Icon className="h-4 w-4 shrink-0" aria-hidden />
        <span className="hidden sm:inline">{label}</span>
        <span className="sm:hidden">{shortLabel}</span>
      </span>
    </th>
  );
}

export function UserNotificationSettingsPage() {
  const { data: user, isLoading: userLoading } = useQuery({ queryKey: ['me'], queryFn: fetchMe });
  const canSubscribe = user?.permissions?.includes('alarms:subscribe_interventions') ?? false;

  const settingsQuery = useQuery({
    queryKey: ['intervention-notifications'],
    queryFn: fetchInterventionNotificationSettings,
    enabled: canSubscribe,
  });

  const [subscriptions, setSubscriptions] = useState<EditableSubscription[]>([]);
  const [savedSnapshot, setSavedSnapshot] = useState('');

  useEffect(() => {
    if (!settingsQuery.data) return;
    setSubscriptions(settingsQuery.data.units);
    setSavedSnapshot(JSON.stringify(settingsQuery.data.units));
  }, [settingsQuery.data]);

  const saveMutation = useMutation({
    mutationFn: () =>
      updateInterventionNotificationSettings(
        subscriptions.map((sub) => ({
          unitId: sub.unitId,
          pushEnabled: sub.pushEnabled,
          frontendEnabled: sub.frontendEnabled,
        })),
      ),
    onSuccess: (data) => {
      setSubscriptions(data.units);
      setSavedSnapshot(JSON.stringify(data.units));
    },
  });

  const dirty = JSON.stringify(subscriptions) !== savedSnapshot;

  const updateUnit = (
    unitId: string,
    patch: Partial<Pick<EditableSubscription, 'pushEnabled' | 'frontendEnabled'>>,
  ) => {
    setSubscriptions((current) =>
      current.map((sub) => (sub.unitId === unitId ? { ...sub, ...patch } : sub)),
    );
  };

  if (userLoading || !user) {
    return (
      <Card>
        <CardContent className="flex items-center justify-center py-16">
          <Loader2 className="h-6 w-6 animate-spin text-muted-foreground" aria-label="Laden" />
        </CardContent>
      </Card>
    );
  }

  if (!canSubscribe) {
    return (
      <Card className="border-border/70 shadow-sm">
        <CardContent className="py-10 text-sm text-muted-foreground">
          Du hast keine Berechtigung, Einsatzbenachrichtigungen zu konfigurieren.
        </CardContent>
      </Card>
    );
  }

  if (settingsQuery.isLoading) {
    return (
      <Card>
        <CardContent className="flex items-center justify-center py-16">
          <Loader2 className="h-6 w-6 animate-spin text-muted-foreground" aria-label="Laden" />
        </CardContent>
      </Card>
    );
  }

  if (settingsQuery.isError) {
    return (
      <Alert variant="destructive">
        {settingsQuery.error instanceof Error
          ? settingsQuery.error.message
          : 'Einstellungen konnten nicht geladen werden'}
      </Alert>
    );
  }

  const entityName = settingsQuery.data?.primaryEntityName;

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-lg font-semibold tracking-tight">Benachrichtigungen</h2>
        <p className="mt-1 text-sm text-muted-foreground">
          Wähle pro Dienstplan, wie du über neue Einsätze informiert werden möchtest
          {entityName ? ` (${entityName})` : ''}.
        </p>
      </div>

      <Card className="overflow-hidden border-border/70 shadow-sm">
        <CardContent className="p-0">
          <div className="overflow-x-auto">
            <table className="w-full min-w-[32rem] text-sm">
              <thead className="bg-muted/50">
                <tr>
                  <th className="px-4 py-3 text-left font-medium text-muted-foreground">
                    Dienstplan
                  </th>
                  <ChannelHeader icon={Smartphone} label="Push" shortLabel="Push" />
                  <ChannelHeader icon={Monitor} label="Frontend" shortLabel="Web" />
                </tr>
              </thead>
              <tbody>
                {subscriptions.length === 0 ? (
                  <tr>
                    <td className="px-4 py-8 text-muted-foreground" colSpan={3}>
                      Für die primäre Einheit sind noch keine Dienstpläne vorhanden.
                    </td>
                  </tr>
                ) : (
                  subscriptions.map((unit) => (
                    <tr key={unit.unitId} className="border-t hover:bg-muted/20">
                      <td className="px-4 py-3">
                        <div className="font-medium">{unit.unitName}</div>
                      </td>
                      <td className="px-4 py-3 text-center">
                        <div className="flex justify-center">
                          <Switch
                            checked={unit.pushEnabled}
                            onCheckedChange={(checked) =>
                              updateUnit(unit.unitId, { pushEnabled: checked })
                            }
                            aria-label={`Push für ${unit.unitName}`}
                          />
                        </div>
                      </td>
                      <td className="px-4 py-3 text-center">
                        <div className="flex justify-center">
                          <Switch
                            checked={unit.frontendEnabled}
                            onCheckedChange={(checked) =>
                              updateUnit(unit.unitId, { frontendEnabled: checked })
                            }
                            aria-label={`Frontend für ${unit.unitName}`}
                          />
                        </div>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </CardContent>
      </Card>

      {saveMutation.isError ? (
        <Alert variant="destructive">
          {saveMutation.error instanceof Error
            ? saveMutation.error.message
            : 'Speichern fehlgeschlagen'}
        </Alert>
      ) : null}

      <div className="flex justify-end">
        <Button
          onClick={() => saveMutation.mutate()}
          disabled={!dirty || saveMutation.isPending || subscriptions.length === 0}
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
      </div>
    </div>
  );
}
