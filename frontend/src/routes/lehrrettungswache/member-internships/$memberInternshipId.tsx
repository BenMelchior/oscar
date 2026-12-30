import { useEffect, useMemo, useState } from 'react';
import { Link, useNavigate, useParams } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { MemberInternshipEvaluationSection } from '@/components/internship/MemberInternshipEvaluationSection';
import { MemberInternshipProgressCard } from '@/components/internship/MemberInternshipProgressCard';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { formatHoursCount } from '@/lib/member-internship-progress';
import { Loader2, Plus, Trash2 } from 'lucide-react';
import {
  addMemberInternshipProlongation,
  fetchAdminMemberInternshipEvaluationFeedbacks,
  fetchAdminMemberInternshipEvaluationStats,
  fetchInternships,
  fetchMemberInternship,
  fetchUsers,
  removeMemberInternshipProlongation,
  updateMemberInternship,
} from '@/lib/admin-api';

type InternshipStatus = 'active' | 'completed' | 'cancelled';

export function MemberInternshipDetailPage() {
  const { memberInternshipId } = useParams({ strict: false }) as { memberInternshipId: string };
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const { data: row, isLoading, isError } = useQuery({
    queryKey: ['lehrrettungswache', 'member-internship', memberInternshipId],
    queryFn: () => fetchMemberInternship(memberInternshipId),
  });

  const { data: internships = [] } = useQuery({
    queryKey: ['lehrrettungswache', 'internships'],
    queryFn: fetchInternships,
    enabled: Boolean(row),
  });

  const { data: users = [] } = useQuery({
    queryKey: ['admin', 'users'],
    queryFn: fetchUsers,
    enabled: Boolean(row),
  });

  const preceptorUsers = useMemo(
    () =>
      users
        .filter((user) => user.isActive && user.roles.includes('internship_preceptor'))
        .filter((user) => user.id !== row?.userId)
        .sort((a, b) => a.displayName.localeCompare(b.displayName)),
    [users, row?.userId]
  );

  const {
    data: stats,
    isLoading: statsLoading,
    isError: statsError,
  } = useQuery({
    queryKey: ['lehrrettungswache', 'member-internship-stats', memberInternshipId],
    queryFn: () => fetchAdminMemberInternshipEvaluationStats(memberInternshipId),
    enabled: Boolean(row),
  });

  const template = useMemo(
    () => internships.find((i) => i.id === row?.internshipId) ?? null,
    [internships, row?.internshipId]
  );

  const [startedDate, setStartedDate] = useState('');
  const [completedDate, setCompletedDate] = useState('');
  const [status, setStatus] = useState<InternshipStatus>('active');
  const [mainPreceptorUserId, setMainPreceptorUserId] = useState('');

  const [extendOpen, setExtendOpen] = useState(false);
  const [extStandby, setExtStandby] = useState('0');
  const [extIncidents, setExtIncidents] = useState('0');

  useEffect(() => {
    if (!row) return;
    setStartedDate(row.startedAt);
    setCompletedDate(row.completedAt ?? '');
    setStatus(row.status);
    setMainPreceptorUserId(row.mainPreceptorUserId ?? '');
  }, [row]);

  const resetExtensionForm = () => {
    setExtStandby('0');
    setExtIncidents('0');
  };

  const invalidateDetail = () => {
    queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'member-internship', memberInternshipId] });
    queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'member-internships'] });
    queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'internships'] });
    queryClient.invalidateQueries({
      queryKey: ['lehrrettungswache', 'member-internship-stats', memberInternshipId],
    });
  };

  const updateMutation = useMutation({
    mutationFn: () =>
      updateMemberInternship(memberInternshipId, {
        mainPreceptorUserId,
        startedAt: startedDate,
        completedAt: completedDate.trim() ? completedDate : null,
        status,
      }),
    onSuccess: () => {
      invalidateDetail();
      navigate({ to: '/training/member-internships' });
    },
  });

  const addProlongationMutation = useMutation({
    mutationFn: (vars: { standbyHours: number; incidents: number }) =>
      addMemberInternshipProlongation(memberInternshipId, vars),
    onSuccess: () => {
      setExtendOpen(false);
      invalidateDetail();
    },
  });

  const removeProlongationMutation = useMutation({
    mutationFn: (prolongationId: string) =>
      removeMemberInternshipProlongation(memberInternshipId, prolongationId),
    onSuccess: () => {
      invalidateDetail();
    },
  });

  const submitProlongation = () => {
    const standbyHours = Number(extStandby);
    const incidents = Number(extIncidents);
    if (
      !Number.isFinite(standbyHours) ||
      !Number.isInteger(standbyHours) ||
      standbyHours < 0 ||
      !Number.isFinite(incidents) ||
      !Number.isInteger(incidents) ||
      incidents < 0
    ) {
      return;
    }
    if (standbyHours === 0 && incidents === 0) {
      return;
    }
    addProlongationMutation.mutate({ standbyHours, incidents });
  };

  if (isLoading || (!row && !isError)) {
    return (
      <AppLayout>
        <div className="flex items-center justify-center py-16 text-muted-foreground">
          <Loader2 className="h-8 w-8 animate-spin" aria-hidden />
        </div>
      </AppLayout>
    );
  }

  if (isError || !row) {
    return (
      <AppLayout>
        <div className="space-y-4">
          <PageHeader title="Praktikant" />
          <p className="text-muted-foreground">Eintrag nicht gefunden.</p>
          <Button variant="outline" asChild>
            <Link to="/training/member-internships">Zurück zur Liste</Link>
          </Button>
        </div>
      </AppLayout>
    );
  }

  const prolongations = row.prolongations ?? [];

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader title="Praktikant bearbeiten" />

        <div className="grid gap-6 lg:grid-cols-12 lg:items-start">
          <div className="space-y-6 lg:col-span-8">
            <form
              className="space-y-6"
              onSubmit={(e) => {
                e.preventDefault();
                if (!startedDate || !mainPreceptorUserId) return;
                updateMutation.mutate();
              }}
            >
              <Card>
                <CardContent className="space-y-4 p-6">
                  <div>
                    <h2 className="font-medium">Mitglied</h2>
                    <p className="mt-1 text-sm text-muted-foreground">
                      {row.userDisplayName}{' '}
                      <span className="text-muted-foreground/80">({row.userHandle})</span>
                    </p>
                  </div>
                  <div>
                    <Label htmlFor="edit-member-internship-template-readonly">Praktikum</Label>
                    <div
                      id="edit-member-internship-template-readonly"
                      className="mt-1.5 flex min-h-10 w-full items-center rounded-xl border border-input bg-muted/30 px-3 py-2 text-sm text-foreground"
                      aria-readonly="true"
                    >
                      {row.internshipName}
                    </div>
                  </div>
                  <div>
                    <Label htmlFor="edit-main-preceptor">Haupt-Praxisbegleiter</Label>
                    <select
                      id="edit-main-preceptor"
                      className="mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                      value={mainPreceptorUserId}
                      onChange={(e) => setMainPreceptorUserId(e.target.value)}
                      required
                    >
                      <option value="">Praxisbegleiter auswählen</option>
                      {mainPreceptorUserId &&
                        !preceptorUsers.some((user) => user.id === mainPreceptorUserId) && (
                          <option value={mainPreceptorUserId}>
                            {row.mainPreceptorDisplayName} ({row.mainPreceptorHandle})
                          </option>
                        )}
                      {preceptorUsers.map((user) => (
                        <option key={user.id} value={user.id}>
                          {user.displayName} ({user.handle})
                        </option>
                      ))}
                    </select>
                  </div>
                  <div className="grid gap-4 sm:grid-cols-2">
                    <div>
                      <Label htmlFor="edit-started-date">Gestartet am</Label>
                      <input
                        id="edit-started-date"
                        type="date"
                        className="mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                        value={startedDate}
                        onChange={(e) => setStartedDate(e.target.value)}
                        required
                      />
                    </div>
                    <div>
                      <Label htmlFor="edit-completed-date">Ende (abgeschlossen)</Label>
                      <input
                        id="edit-completed-date"
                        type="date"
                        className="mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                        value={completedDate}
                        onChange={(e) => setCompletedDate(e.target.value)}
                      />
                    </div>
                  </div>
                  <div>
                    <Label htmlFor="edit-member-internship-status">Status</Label>
                    <select
                      id="edit-member-internship-status"
                      className="mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                      value={status}
                      onChange={(e) => setStatus(e.target.value as InternshipStatus)}
                      required
                    >
                      <option value="active">Aktiv</option>
                      <option value="completed">Abgeschlossen</option>
                      <option value="cancelled">Abgebrochen</option>
                    </select>
                  </div>
                </CardContent>
              </Card>

              <div className="flex flex-wrap gap-2">
                <Button type="submit" disabled={updateMutation.isPending || !startedDate}>
                  {updateMutation.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                  Speichern
                </Button>
                <Button type="button" variant="outline" asChild>
                  <Link to="/training/member-internships">Abbrechen</Link>
                </Button>
              </div>
            </form>

            {statsLoading && (
              <div className="flex items-center justify-center gap-2 rounded-2xl border border-border py-12 text-muted-foreground">
                <Loader2 className="h-5 w-5 animate-spin" />
                Fortschritt wird geladen…
              </div>
            )}

            {statsError && (
              <Card className="border-destructive/50">
                <CardContent className="py-6 text-sm text-destructive">
                  Fortschrittsdaten konnten nicht geladen werden.
                </CardContent>
              </Card>
            )}

            {stats && (
              <>
                <MemberInternshipProgressCard
                  points={stats.points}
                  completedStandbyHours={stats.completedStandbyHours}
                  requiredStandbyHours={stats.requiredStandbyHours}
                  completedIncidents={stats.completedIncidents}
                  requiredIncidents={stats.requiredIncidents}
                />
                <MemberInternshipEvaluationSection
                  memberInternshipId={memberInternshipId}
                  status={stats.status}
                  points={stats.points}
                  fetchFeedbacks={fetchAdminMemberInternshipEvaluationFeedbacks}
                  feedbacksQueryKeyPrefix="admin-member-internship-evaluation-feedbacks"
                />
              </>
            )}
          </div>

          <div className="space-y-6 lg:col-span-4">
            <Card>
              <CardContent className="space-y-4 p-6">
                <h2 className="font-medium">Praktikumsvorgaben</h2>
                {template?.description ? (
                  <p className="text-sm text-muted-foreground">{template.description}</p>
                ) : (
                  <p className="text-sm text-muted-foreground">Keine Beschreibung hinterlegt.</p>
                )}
                <dl className="grid gap-3 text-sm">
                  {template?.trackStandbyHours && (
                    <div className="flex items-center justify-between gap-4">
                      <dt className="text-muted-foreground">Bereitschaftsstunden</dt>
                      <dd className="font-medium tabular-nums">
                        {template?.standbyHours != null
                          ? `${formatHoursCount(template.standbyHours)} Std.`
                          : '—'}
                      </dd>
                    </div>
                  )}
                  {template?.trackIncidents && (
                    <div className="flex items-center justify-between gap-4">
                      <dt className="text-muted-foreground">Einsätze</dt>
                      <dd className="font-medium tabular-nums">
                        {template?.incidents != null ? template.incidents : '—'}
                      </dd>
                    </div>
                  )}
                </dl>
                {stats && (
                  <>
                    <div className="border-t border-border pt-4">
                      <h3 className="text-sm font-medium">Absolviert</h3>
                    </div>
                    <dl className="grid gap-3 text-sm">
                      {stats.requiredStandbyHours != null && stats.requiredStandbyHours > 0 && (
                        <div className="flex items-center justify-between gap-4">
                          <dt className="text-muted-foreground">Bereitschaftsstunden</dt>
                          <dd className="font-medium tabular-nums">
                            {formatHoursCount(stats.completedStandbyHours)} Std.
                          </dd>
                        </div>
                      )}
                      {stats.requiredIncidents != null && stats.requiredIncidents > 0 && (
                        <div className="flex items-center justify-between gap-4">
                          <dt className="text-muted-foreground">Einsätze</dt>
                          <dd className="font-medium tabular-nums">{stats.completedIncidents}</dd>
                        </div>
                      )}
                    </dl>
                  </>
                )}
              </CardContent>
            </Card>

            <Card>
              <CardContent className="space-y-4 p-6">
                <div>
                  <h2 className="font-medium">Verlängerungen</h2>
                  <p className="mt-1 text-sm text-muted-foreground">
                    Erhöht die noch zu absolvierenden Stunden oder Einsätze für dieses Praktikum.
                  </p>
                </div>
                {stats && (stats.requiredStandbyHours != null || stats.requiredIncidents != null) && (
                  <dl className="grid gap-2 rounded-lg border border-border/70 bg-muted/20 px-3 py-2 text-sm">
                    {stats.requiredStandbyHours != null && stats.requiredStandbyHours > 0 && (
                      <div className="flex items-center justify-between gap-4">
                        <dt className="text-muted-foreground">Erforderliche Bereitschaft</dt>
                        <dd className="font-medium tabular-nums">
                          {formatHoursCount(stats.requiredStandbyHours)} Std.
                        </dd>
                      </div>
                    )}
                    {stats.requiredIncidents != null && stats.requiredIncidents > 0 && (
                      <div className="flex items-center justify-between gap-4">
                        <dt className="text-muted-foreground">Erforderliche Einsätze</dt>
                        <dd className="font-medium tabular-nums">{stats.requiredIncidents}</dd>
                      </div>
                    )}
                  </dl>
                )}
                {prolongations.length === 0 ? (
                  <p className="text-sm text-muted-foreground">Noch keine Verlängerung erfasst.</p>
                ) : (
                  <ul className="space-y-2">
                    {prolongations.map((prolongation) => (
                      <li
                        key={prolongation.id}
                        className="flex items-center justify-between gap-2 rounded-lg border border-border/70 px-3 py-2 text-sm"
                      >
                        <div className="min-w-0 flex-1">
                          <div>
                            {prolongation.standbyHours > 0 && (
                              <span>+{formatHoursCount(prolongation.standbyHours)} Std. Bereitschaft</span>
                            )}
                            {prolongation.standbyHours > 0 && prolongation.incidents > 0 && (
                              <span>{' · '}</span>
                            )}
                            {prolongation.incidents > 0 && (
                              <span>+{prolongation.incidents} Einsätze</span>
                            )}
                          </div>
                          <div className="text-xs text-muted-foreground">
                            {new Date(prolongation.createdAt).toLocaleString('de-DE', {
                              dateStyle: 'short',
                              timeStyle: 'short',
                            })}
                          </div>
                        </div>
                        <Button
                          type="button"
                          size="icon"
                          variant="ghost"
                          className="h-8 w-8 shrink-0 text-destructive hover:text-destructive"
                          disabled={removeProlongationMutation.isPending}
                          onClick={() => removeProlongationMutation.mutate(prolongation.id)}
                          aria-label="Verlängerung entfernen"
                        >
                          <Trash2 className="h-4 w-4" />
                        </Button>
                      </li>
                    ))}
                  </ul>
                )}
                <Button
                  type="button"
                  variant="secondary"
                  className="w-full"
                  disabled={status !== 'active'}
                  onClick={() => {
                    resetExtensionForm();
                    setExtendOpen(true);
                  }}
                >
                  <Plus className="mr-2 h-4 w-4" />
                  Verlängerung hinzufügen
                </Button>
              </CardContent>
            </Card>
          </div>
        </div>

        <Dialog open={extendOpen} onOpenChange={setExtendOpen}>
          <DialogContent className="sm:max-w-md">
            <DialogHeader>
              <DialogTitle>Verlängerung hinzufügen</DialogTitle>
            </DialogHeader>
            <p className="text-sm text-muted-foreground">
              Zusätzliche Bereitschaftsstunden oder Einsätze werden zum noch zu erfüllenden Ziel
              addiert.
            </p>
            <div className="grid gap-4 py-2">
              {template?.trackStandbyHours && (
                <div>
                  <Label htmlFor="extend-standby-hours">Zusätzliche Bereitschaftsstunden</Label>
                  <Input
                    id="extend-standby-hours"
                    type="number"
                    min={0}
                    step={1}
                    className="mt-1.5"
                    value={extStandby}
                    onChange={(e) => setExtStandby(e.target.value)}
                  />
                </div>
              )}
              {template?.trackIncidents && (
                <div>
                  <Label htmlFor="extend-incidents">Zusätzliche Einsätze</Label>
                  <Input
                    id="extend-incidents"
                    type="number"
                    min={0}
                    step={1}
                    className="mt-1.5"
                    value={extIncidents}
                    onChange={(e) => setExtIncidents(e.target.value)}
                  />
                </div>
              )}
            </div>
            <DialogFooter className="gap-2 sm:gap-0">
              <DialogClose asChild>
                <Button type="button" variant="outline">
                  Abbrechen
                </Button>
              </DialogClose>
              <Button
                type="button"
                disabled={addProlongationMutation.isPending}
                onClick={submitProlongation}
              >
                {addProlongationMutation.isPending && (
                  <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                )}
                Speichern
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      </div>
    </AppLayout>
  );
}
