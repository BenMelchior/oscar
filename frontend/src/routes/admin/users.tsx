import { useState } from 'react';
import { Link } from '@tanstack/react-router';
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
  DialogTrigger,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Badge } from '@/components/ui/badge';
import { createAdminUser, fetchUsers, updateUser, type UserListItem } from '@/lib/admin-api';
import { fetchMe } from '@/lib/auth';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { Loader2, Pencil, Plus, Search } from 'lucide-react';

function CreateUserForm({
  onSuccess,
  inDialog = false,
}: {
  onSuccess: () => void;
  inDialog?: boolean;
}) {
  const [firstname, setFirstname] = useState('');
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const [handle, setHandle] = useState('');
  const queryClient = useQueryClient();

  const createMutation = useMutation({
    mutationFn: () =>
      createAdminUser({
        firstname: firstname || null,
        name: name || null,
        email,
        handle,
      }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'users'] });
      onSuccess();
    },
  });

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    createMutation.mutate();
  };

  return (
    <form onSubmit={handleSubmit} className="space-y-4">
      <div className="grid gap-4 sm:grid-cols-2">
        <div>
          <Label htmlFor="firstname">Vorname</Label>
          <Input
            id="firstname"
            value={firstname}
            onChange={(e) => setFirstname(e.target.value)}
          />
        </div>
        <div>
          <Label htmlFor="name">Nachname</Label>
          <Input
            id="name"
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
        </div>
      </div>
      <div>
        <Label htmlFor="email">Email *</Label>
        <Input
          id="email"
          type="email"
          value={email}
          onChange={(e) => setEmail(e.target.value)}
          required
        />
      </div>
      <div>
        <Label htmlFor="handle">Kennung * (z. B. MUMA01)</Label>
        <Input
          id="handle"
          value={handle}
          onChange={(e) => setHandle(e.target.value.toUpperCase())}
          maxLength={6}
          required
        />
      </div>
      <div className="flex justify-end gap-2 pt-2">
        {inDialog ? (
          <DialogClose asChild>
            <Button type="button" variant="outline">
              Abbrechen
            </Button>
          </DialogClose>
        ) : null}
        <Button type="submit" disabled={createMutation.isPending}>
          {createMutation.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
          Benutzer erstellen
        </Button>
      </div>
    </form>
  );
}

function UserRow({
  user,
  canManageUsers,
  canActivateUsers,
}: {
  user: UserListItem;
  canManageUsers: boolean;
  canActivateUsers: boolean;
}) {
  const queryClient = useQueryClient();
  const toggleActiveMutation = useMutation({
    mutationFn: () => updateUser(user.id, { isActive: !user.isActive }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'users'] });
    },
  });
  const canToggleStatus =
    canManageUsers || (canActivateUsers && !user.isActive);

  return (
    <tr className="border-b border-border last:border-0 hover:bg-muted/30 transition-colors">
      <td className="px-5 py-3.5">
        <Link
          to="/admin/users/$userId"
          params={{ userId: user.id }}
          className="font-medium hover:underline"
        >
          {user.displayName || user.handle}
        </Link>
        <div className="text-xs text-muted-foreground">{user.handle}</div>
      </td>
      <td className="px-5 py-3.5">{user.email ?? '—'}</td>
      <td className="px-5 py-3.5">
        {canToggleStatus ? (
          <button
            type="button"
            onClick={() => toggleActiveMutation.mutate()}
            disabled={toggleActiveMutation.isPending}
            className="rounded-full focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 disabled:opacity-50"
            aria-label={user.isActive ? 'Zum Deaktivieren klicken' : 'Zum Aktivieren klicken'}
          >
            <Badge variant={user.isActive ? 'success' : 'secondary'}>
              {user.isActive ? 'Aktiv' : 'Inaktiv'}
            </Badge>
          </button>
        ) : (
          <Badge variant={user.isActive ? 'success' : 'secondary'}>
            {user.isActive ? 'Aktiv' : 'Inaktiv'}
          </Badge>
        )}
      </td>
      <td className="px-5 py-3.5 text-right w-20">
        <Link to="/admin/users/$userId" params={{ userId: user.id }}>
          <Button size="icon" variant="ghost" className="h-8 w-8" aria-label="Benutzer bearbeiten">
            <Pencil className="h-4 w-4" />
          </Button>
        </Link>
      </td>
    </tr>
  );
}

export function AdminUsersPage() {
  const [createOpen, setCreateOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const [statusFilter, setStatusFilter] = useState<'active' | 'inactive' | 'all'>('active');

  const { data: currentUser } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
  });
  const canManageUsers = currentUser?.permissions.includes('users:update') ?? false;
  const canCreateUsers = currentUser?.permissions.includes('users:create') ?? false;
  const canActivateUsers =
    canManageUsers || (currentUser?.permissions.includes('users:activate') ?? false);

  const { data: users, isLoading } = useQuery({
    queryKey: ['admin', 'users'],
    queryFn: fetchUsers,
  });

  const effectiveStatusFilter =
    canActivateUsers && !canManageUsers ? 'inactive' : statusFilter;

  const filteredUsers =
    users?.filter((u) => {
      const matchesStatus =
        effectiveStatusFilter === 'all' ||
        (effectiveStatusFilter === 'active' && u.isActive) ||
        (effectiveStatusFilter === 'inactive' && !u.isActive);
      if (!matchesStatus) return false;

      if (!searchQuery.trim()) return true;
      const q = searchQuery.trim().toLowerCase();
      const displayName = (u.displayName ?? '').toLowerCase();
      const handle = (u.handle ?? '').toLowerCase();
      return displayName.includes(q) || handle.includes(q);
    }) ?? [];

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader
          title="Benutzerverwaltung"
          action={
            canCreateUsers ? (
            <Dialog open={createOpen} onOpenChange={setCreateOpen}>
            <DialogTrigger asChild>
              <Button>
                <Plus className="mr-2 h-4 w-4" />
                Neuer Benutzer
              </Button>
            </DialogTrigger>
            <DialogContent className="sm:max-w-md">
              <DialogHeader>
                <DialogTitle>Benutzer erstellen</DialogTitle>
                <DialogDescription>
                  Lege einen neuen Benutzer an. Der Benutzer wird zunächst inaktiv erstellt.
                </DialogDescription>
              </DialogHeader>
              <CreateUserForm onSuccess={() => setCreateOpen(false)} inDialog />
            </DialogContent>
          </Dialog>
            ) : undefined
          }
        />

        {!isLoading && users && (
          <Card>
          <CardContent className="flex flex-wrap items-center gap-4 p-5">
            <div className="relative flex-1 min-w-[200px]">
              <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
              <Input
                placeholder="Nach Name oder Kennung suchen..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="pl-9"
              />
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-sm text-muted-foreground">Status:</span>
              {canManageUsers ? (
              <div className="flex rounded-xl border border-border">
                <button
                  type="button"
                  onClick={() => setStatusFilter('active')}
                  className={`rounded-l-xl px-3 py-1.5 text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${
                    statusFilter === 'active'
                      ? 'bg-primary text-primary-foreground'
                      : 'bg-background hover:bg-muted'
                  }`}
                >
                  Aktiv
                </button>
                <button
                  type="button"
                  onClick={() => setStatusFilter('inactive')}
                  className={`border-x border-border px-3 py-1.5 text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${
                    statusFilter === 'inactive'
                      ? 'bg-primary text-primary-foreground'
                      : 'bg-background hover:bg-muted'
                  }`}
                >
                  Inaktiv
                </button>
                <button
                  type="button"
                  onClick={() => setStatusFilter('all')}
                  className={`rounded-r-xl px-3 py-1.5 text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${
                    statusFilter === 'all'
                      ? 'bg-primary text-primary-foreground'
                      : 'bg-background hover:bg-muted'
                  }`}
                >
                  All
                </button>
              </div>
              ) : (
                <Badge variant="secondary">Inaktiv</Badge>
              )}
            </div>
          </CardContent>
          </Card>
        )}

        {isLoading && (
          <div className="flex items-center justify-center gap-2 py-12">
            <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
            <span className="text-sm text-muted-foreground">Benutzer werden geladen...</span>
          </div>
        )}

        {!isLoading && users && (
          <Card className="overflow-hidden">
            <CardContent className="p-0">
            <div className="px-4 py-2 text-xs text-muted-foreground sm:hidden">Horizontal wischen für weitere Spalten</div>
            <div className="overflow-x-auto">
            <table className="w-full min-w-[640px] text-sm">
              <thead>
                <tr className="border-b border-border bg-muted/40">
                  <th className="px-5 py-3 text-left font-medium">Benutzer</th>
                  <th className="px-5 py-3 text-left font-medium">Email</th>
                  <th className="px-5 py-3 text-left font-medium">Status</th>
                  <th className="px-5 py-3 text-right font-medium w-20">Aktionen</th>
                </tr>
              </thead>
              <tbody>
                {filteredUsers.length === 0 ? (
                  <tr>
                    <td colSpan={4} className="px-5 py-12 text-center text-muted-foreground">
                      Keine Benutzer passen zu den Filtern.
                    </td>
                  </tr>
                ) : (
                  filteredUsers.map((u) => (
                    <UserRow
                      key={u.id}
                      user={u}
                      canManageUsers={canManageUsers}
                      canActivateUsers={canActivateUsers}
                    />
                  ))
                )}
              </tbody>
            </table>
            </div>
            </CardContent>
          </Card>
        )}
      </div>
    </AppLayout>
  );
}
