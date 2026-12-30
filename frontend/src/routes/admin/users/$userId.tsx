import { useEffect, useState } from 'react';
import { Link, useNavigate, useParams } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { Card, CardContent } from '@/components/ui/card';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Badge } from '@/components/ui/badge';
import {
  deleteUser,
  fetchGroups,
  fetchUserAuditLogs,
  fetchUsers,
  removeGroupUser,
  updateUser,
  addGroupUser,
} from '@/lib/admin-api';
import { fetchMe } from '@/lib/auth';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { AdminNameSuggestInput } from '@/components/admin/AdminSuggestInputs';
import { ArrowLeft, Loader2, Trash2 } from 'lucide-react';

function isValidEmail(value: string | null | undefined): boolean {
  const email = (value ?? '').trim();
  if (!email || email.includes(' ')) return false;
  const parts = email.split('@');
  if (parts.length !== 2) return false;
  const [local, domain] = parts;
  return !!local && domain.includes('.') && !domain.startsWith('.') && !domain.endsWith('.');
}

export function AdminUserDetailPage() {
  const params = useParams({ strict: false });
  const userId = params?.userId ?? '';
  const queryClient = useQueryClient();

  const { data: currentUser } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
  });
  const canManageUsers = currentUser?.permissions.includes('users:update') ?? false;
  const canDeleteUsers =
    (currentUser?.permissions.includes('users:delete') ?? false) && currentUser?.id !== userId;
  const navigate = useNavigate();
  const [deleteModalOpen, setDeleteModalOpen] = useState(false);
  const [deleteError, setDeleteError] = useState<string | null>(null);

  const { data: user, isLoading } = useQuery({
    queryKey: ['admin', 'users'],
    queryFn: fetchUsers,
    select: (users) => users.find((u) => u.id === userId),
    enabled: !!userId,
  });

  const { data: groups } = useQuery({
    queryKey: ['admin', 'groups'],
    queryFn: fetchGroups,
    enabled: canManageUsers,
  });

  const { data: userAuditLogs } = useQuery({
    queryKey: ['admin', 'users', userId, 'audit'],
    queryFn: () => fetchUserAuditLogs(userId, { limit: 25 }),
    enabled: !!userId && canManageUsers,
  });

  const [firstname, setFirstname] = useState(user?.firstname ?? '');
  const [name, setName] = useState(user?.name ?? '');
  const [email, setEmail] = useState(user?.email ?? '');
  const [activationEmail, setActivationEmail] = useState(user?.email ?? '');
  const [activationModalOpen, setActivationModalOpen] = useState(false);
  const [activationStatus, setActivationStatus] = useState<string | null>(null);
  const [lockModalOpen, setLockModalOpen] = useState(false);
  const [lockReasonPreset, setLockReasonPreset] = useState('');
  const [lockReasonCustom, setLockReasonCustom] = useState('');
  const [lockStatus, setLockStatus] = useState<string | null>(null);

  const lockReasonOptions = [
    'Abmeldung',
    'Abmeldung (temporär)',
  ];

  useEffect(() => {
    if (user) {
      setFirstname(user.firstname ?? '');
      setName(user.name ?? '');
      setEmail(user.email ?? '');
      setActivationEmail(user.email ?? '');
    }
  }, [user]);

  const updateMutation = useMutation({
    mutationFn: () =>
      updateUser(userId, {
        firstname: firstname || undefined,
        name: name || undefined,
        email: email || null,
      }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'users'] });
    },
  });

  const addGroupMutation = useMutation({
    mutationFn: (groupId: string) => addGroupUser(groupId, userId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'users'] });
    },
  });

  const removeGroupMutation = useMutation({
    mutationFn: (groupId: string) => removeGroupUser(groupId, userId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'users'] });
    },
  });

  const activateUserMutation = useMutation({
    mutationFn: (nextEmail?: string) =>
      updateUser(userId, {
        isActive: true,
        email: nextEmail ?? undefined,
      }),
    onSuccess: async () => {
      setActivationStatus('Benutzer wurde aktiviert. Eine Aktivierungs-E-Mail wurde gesendet.');
      setActivationModalOpen(false);
      await queryClient.invalidateQueries({ queryKey: ['admin', 'users'] });
      await queryClient.refetchQueries({ queryKey: ['admin', 'users'] });
    },
    onError: (error) => {
      setActivationStatus(
        error instanceof Error ? error.message : 'Aktivierung fehlgeschlagen. Bitte erneut versuchen.'
      );
    },
  });

  const deleteUserMutation = useMutation({
    mutationFn: () => deleteUser(userId),
    onSuccess: async () => {
      setDeleteModalOpen(false);
      await queryClient.invalidateQueries({ queryKey: ['admin', 'users'] });
      await navigate({ to: '/admin/users' });
    },
    onError: (error) => {
      setDeleteError(
        error instanceof Error ? error.message : 'Löschen fehlgeschlagen. Bitte erneut versuchen.'
      );
    },
  });

  const deactivateUserMutation = useMutation({
    mutationFn: (payload: { deactivationReasonPreset?: string; deactivationReason?: string }) =>
      updateUser(userId, {
        isActive: false,
        deactivationReasonPreset: payload.deactivationReasonPreset,
        deactivationReason: payload.deactivationReason,
      }),
    onSuccess: async () => {
      setLockStatus('Benutzer wurde gesperrt. Eine Benachrichtigungs-E-Mail wurde gesendet.');
      setLockModalOpen(false);
      setLockReasonPreset('');
      setLockReasonCustom('');
      await queryClient.invalidateQueries({ queryKey: ['admin', 'users'] });
      await queryClient.refetchQueries({ queryKey: ['admin', 'users'] });
    },
    onError: (error) => {
      setLockStatus(
        error instanceof Error ? error.message : 'Sperrung fehlgeschlagen. Bitte erneut versuchen.'
      );
    },
  });

  const availableGroups = groups?.filter((g) => !user?.groupNames.includes(g.name)) ?? [];
  const canActivateUser = isValidEmail(user?.email);
  const hasValidActivationEmailInput = isValidEmail(activationEmail);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    updateMutation.mutate();
  };

  const handleActivateClick = () => {
    setActivationStatus(null);
    if (canActivateUser) {
      activateUserMutation.mutate(undefined);
      return;
    }
    setActivationEmail(email);
    setActivationModalOpen(true);
  };

  const handleActivateWithEmailSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!hasValidActivationEmailInput) {
      setActivationStatus('Bitte eine gültige E-Mail-Adresse eingeben.');
      return;
    }
    setActivationStatus(null);
    activateUserMutation.mutate(activationEmail.trim());
  };

  const hasLockReason = !!lockReasonPreset || !!lockReasonCustom.trim();
  const dateFormatter = new Intl.DateTimeFormat('de-DE', { dateStyle: 'short' });
  const timeFormatter = new Intl.DateTimeFormat('de-DE', { timeStyle: 'short' });

  const handleOpenLockModal = () => {
    setLockStatus(null);
    setLockReasonPreset('');
    setLockReasonCustom('');
    setLockModalOpen(true);
  };

  const handleLockSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!hasLockReason) {
      setLockStatus('Bitte mindestens einen Sperrgrund auswählen oder eingeben.');
      return;
    }
    setLockStatus(null);
    deactivateUserMutation.mutate({
      deactivationReasonPreset: lockReasonPreset || undefined,
      deactivationReason: lockReasonCustom.trim() || undefined,
    });
  };

  if (isLoading || !user) {
    return (
      <AppLayout>
        <div className="flex items-center justify-center gap-2 py-12">
          {isLoading ? (
            <>
              <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
              <span className="text-sm text-muted-foreground">Benutzer wird geladen...</span>
            </>
          ) : (
            <div className="text-center">
              <p className="text-muted-foreground">Benutzer nicht gefunden.</p>
              <Link
                to="/admin/users"
                className="mt-2 inline-flex items-center gap-1 text-sm text-primary hover:underline"
              >
                <ArrowLeft className="h-4 w-4" />
                Zurück zu Benutzern
              </Link>
            </div>
          )}
        </div>
      </AppLayout>
    );
  }

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader title={canManageUsers ? 'Benutzer bearbeiten' : 'Benutzer aktivieren'} />

        <Dialog open={activationModalOpen} onOpenChange={setActivationModalOpen}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>E-Mail für Aktivierung</DialogTitle>
              <DialogDescription>
                Bitte hinterlege eine gültige E-Mail-Adresse. Danach wird das Konto aktiviert.
              </DialogDescription>
            </DialogHeader>
            <form onSubmit={handleActivateWithEmailSubmit} className="space-y-4">
              {activationStatus && (
                <p className="text-sm text-muted-foreground">{activationStatus}</p>
              )}
              <div>
                <Label htmlFor="activation-email">E-Mail</Label>
                <Input
                  id="activation-email"
                  type="email"
                  value={activationEmail}
                  onChange={(e) => setActivationEmail(e.target.value)}
                  placeholder="name@beispiel.de"
                />
              </div>
              <div className="flex justify-end gap-2">
                <DialogClose asChild>
                  <Button type="button" variant="outline">
                    Abbrechen
                  </Button>
                </DialogClose>
                <Button
                  type="submit"
                  disabled={activateUserMutation.isPending || !hasValidActivationEmailInput}
                >
                  {activateUserMutation.isPending && (
                    <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                  )}
                  Speichern und aktivieren
                </Button>
              </div>
            </form>
          </DialogContent>
        </Dialog>

        <Dialog open={lockModalOpen} onOpenChange={setLockModalOpen}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Benutzer sperren</DialogTitle>
              <DialogDescription>
                Wähle einen Grund aus oder gib einen eigenen Grund ein. Der Benutzer wird danach
                gesperrt und per E-Mail informiert.
              </DialogDescription>
            </DialogHeader>
            <form onSubmit={handleLockSubmit} className="space-y-4">
              {lockStatus && <p className="text-sm text-muted-foreground">{lockStatus}</p>}
              <div className="space-y-2">
                <Label htmlFor="lock-reason-preset">Vordefinierter Grund</Label>
                <select
                  id="lock-reason-preset"
                  value={lockReasonPreset}
                  onChange={(e) => setLockReasonPreset(e.target.value)}
                  className="flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                >
                  <option value="">Bitte wählen</option>
                  {lockReasonOptions.map((reason) => (
                    <option key={reason} value={reason}>
                      {reason}
                    </option>
                  ))}
                </select>
              </div>
              <div className="space-y-2">
                <Label htmlFor="lock-reason-custom">Eigener Grund (optional)</Label>
                <Input
                  id="lock-reason-custom"
                  value={lockReasonCustom}
                  onChange={(e) => setLockReasonCustom(e.target.value)}
                  placeholder="Eigener Grund..."
                />
              </div>
              <div className="flex justify-end gap-2">
                <DialogClose asChild>
                  <Button type="button" variant="outline">
                    Abbrechen
                  </Button>
                </DialogClose>
                <Button
                  type="submit"
                  variant="destructive"
                  disabled={deactivateUserMutation.isPending || !hasLockReason}
                >
                  {deactivateUserMutation.isPending && (
                    <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                  )}
                  Benutzer sperren
                </Button>
              </div>
            </form>
          </DialogContent>
        </Dialog>

        <form onSubmit={handleSubmit}>
          <div className="grid gap-8 lg:grid-cols-12">
            <div className="space-y-4 lg:col-span-8">
              <Card>
                <CardContent className="p-6 space-y-4">
                  <div className="flex items-center gap-2">
                    <h2 className="font-medium">Profil</h2>
                    <Badge variant={user.isActive ? 'success' : 'secondary'}>
                      {user.isActive ? 'Aktiv' : 'Inaktiv'}
                    </Badge>
                  </div>
                  <div>
                    <Label htmlFor="handle">Handle</Label>
                    <Input
                      id="handle"
                      value={user.handle}
                      readOnly
                      className="bg-muted/50 cursor-not-allowed"
                    />
                  </div>
                  <div className="grid gap-4 sm:grid-cols-2">
                    <div>
                      <Label htmlFor="firstname">Vorname</Label>
                      <Input
                        id="firstname"
                        value={firstname}
                        onChange={(e) => setFirstname(e.target.value)}
                        readOnly={!canManageUsers}
                        className={!canManageUsers ? 'bg-muted/50 cursor-not-allowed' : undefined}
                      />
                    </div>
                    <div>
                      <Label htmlFor="name">Nachname</Label>
                      <Input
                        id="name"
                        value={name}
                        onChange={(e) => setName(e.target.value)}
                        readOnly={!canManageUsers}
                        className={!canManageUsers ? 'bg-muted/50 cursor-not-allowed' : undefined}
                      />
                    </div>
                  </div>
                  <div>
                    <Label htmlFor="email">Email</Label>
                    <Input
                      id="email"
                      type="email"
                      value={email}
                      onChange={(e) => setEmail(e.target.value)}
                      readOnly={!canManageUsers}
                      className={!canManageUsers ? 'bg-muted/50 cursor-not-allowed' : undefined}
                    />
                  </div>
                </CardContent>
              </Card>
              {canManageUsers && (
              <Button type="submit" disabled={updateMutation.isPending}>
                {updateMutation.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                Änderungen speichern
              </Button>
              )}
            </div>

            <div className="space-y-6 lg:col-span-4">
              <Card>
                <CardContent className="p-6 space-y-3">
                  <h2 className="font-medium">Aufgaben</h2>
                  {!user.isActive ? (
                    <div className="space-y-2">
                      <Button
                        type="button"
                        variant="link"
                        onClick={handleActivateClick}
                        disabled={activateUserMutation.isPending}
                        className="h-auto p-0"
                      >
                        {activateUserMutation.isPending
                          ? 'Aktiviere Benutzer...'
                          : 'Benutzer aktivieren'}
                      </Button>
                    </div>
                  ) : canManageUsers ? (
                    <div className="space-y-2">
                      <Button
                        type="button"
                        variant="link"
                        onClick={handleOpenLockModal}
                        disabled={deactivateUserMutation.isPending}
                        className="h-auto p-0 text-destructive"
                      >
                        {deactivateUserMutation.isPending
                          ? 'Sperre Benutzer...'
                          : 'Benutzer sperren'}
                      </Button>
                    </div>
                  ) : (
                    <p className="text-sm text-muted-foreground">Konto ist aktiv.</p>
                  )}
                </CardContent>
              </Card>

              {canManageUsers && (
              <Card>
                <CardContent className="p-6 space-y-3">
                  <h2 className="font-medium">Gruppen</h2>
                  <div className="space-y-1.5">
                    <Label htmlFor="add-group-search" className="text-xs text-muted-foreground">
                      Gruppe hinzufügen
                    </Label>
                    <AdminNameSuggestInput
                      id="add-group-search"
                      options={availableGroups.map((g) => ({
                        value: g.id,
                        label: g.name,
                        hint: g.description ?? undefined,
                      }))}
                      onPick={(groupId) => addGroupMutation.mutate(groupId)}
                      disabled={availableGroups.length === 0}
                      placeholder={
                        availableGroups.length === 0
                          ? 'Keine weiteren Gruppen verfügbar'
                          : 'Gruppen nach Name suchen...'
                      }
                    />
                  </div>
                  <div className="flex flex-wrap gap-2">
                    {user.groupNames.map((gn) => {
                      const grp = groups?.find((g) => g.name === gn);
                      return grp ? (
                        <span
                          key={grp.id}
                          className="inline-flex items-center gap-1 rounded bg-muted px-2 py-1 text-sm"
                        >
                          {gn}
                          <button
                            type="button"
                            onClick={() => removeGroupMutation.mutate(grp.id)}
                            className="text-muted-foreground hover:text-destructive focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded"
                            aria-label={`${gn} entfernen`}
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </span>
                      ) : (
                        <span key={gn} className="rounded bg-muted px-2 py-1 text-sm">
                          {gn}
                        </span>
                      );
                    })}
                  </div>
                </CardContent>
              </Card>
              )}

              <Card>
                <CardContent className="p-6 space-y-3">
                  <h2 className="font-medium">Einheiten</h2>
                  <div className="flex flex-wrap gap-2">
                    {user.entityNames.length === 0 ? (
                      <span className="text-sm text-muted-foreground">—</span>
                    ) : (
                      user.entityNames.map((en) => (
                        <span key={en} className="rounded bg-muted px-2 py-1 text-sm">
                          {en}
                        </span>
                      ))
                    )}
                  </div>
                </CardContent>
              </Card>

              {canManageUsers && (
              <Card>
                <CardContent className="p-6 space-y-3">
                  <h2 className="font-medium">Aktivität</h2>
                  <div className="space-y-2">
                    {(userAuditLogs?.items ?? []).slice(0, 10).map((entry) => (
                      <div key={entry.id} className="rounded border border-border p-2">
                        <div className="text-sm font-medium">{entry.action}</div>
                        <div className="text-xs text-muted-foreground">
                          {dateFormatter.format(new Date(entry.createdAt))},{' '}
                          {timeFormatter.format(new Date(entry.createdAt))}
                        </div>
                      </div>
                    ))}
                    {!userAuditLogs || userAuditLogs.items.length === 0 ? (
                      <div className="text-sm text-muted-foreground">Keine Einträge vorhanden.</div>
                    ) : null}
                  </div>
                </CardContent>
              </Card>
              )}
            </div>
          </div>
        </form>

        {canDeleteUsers && (
          <Card>
            <CardContent className="flex flex-col gap-3 p-5 sm:flex-row sm:items-center sm:justify-between">
              <div>
                <div className="font-medium">Personenbezogene Daten löschen</div>
                <p className="text-sm text-muted-foreground">
                  Auf Anfrage der Person: Name, E-Mail, Matrikel, Gruppen, Geräte, Zugänge und
                  eigene Praktikumsbewertungen werden gelöscht. Dienstpläne, Rückmeldungen und
                  Anwesenheiten bleiben ohne Namen für die Statistik erhalten.
                </p>
              </div>
              <Button
                type="button"
                variant="destructive"
                onClick={() => {
                  setDeleteError(null);
                  setDeleteModalOpen(true);
                }}
              >
                <Trash2 className="mr-2 h-4 w-4" />
                Daten löschen
              </Button>
            </CardContent>
          </Card>
        )}

        <Dialog open={deleteModalOpen} onOpenChange={setDeleteModalOpen}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Daten endgültig löschen?</DialogTitle>
              <DialogDescription>
                Die Daten von {user?.displayName || user?.handle} werden unwiderruflich gelöscht.
                Das Konto kann danach nicht wiederhergestellt werden.
              </DialogDescription>
            </DialogHeader>
            {deleteError && <p className="text-sm text-destructive">{deleteError}</p>}
            <div className="flex justify-end gap-2">
              <DialogClose asChild>
                <Button type="button" variant="outline">
                  Abbrechen
                </Button>
              </DialogClose>
              <Button
                type="button"
                variant="destructive"
                disabled={deleteUserMutation.isPending}
                onClick={() => deleteUserMutation.mutate()}
              >
                {deleteUserMutation.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                Endgültig löschen
              </Button>
            </div>
          </DialogContent>
        </Dialog>
      </div>
    </AppLayout>
  );
}
