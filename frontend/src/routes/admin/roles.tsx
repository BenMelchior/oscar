import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { Card, CardContent } from '@/components/ui/card';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog';
import {
  fetchRoles,
  createRole,
  type RoleListItem,
} from '@/lib/admin-api';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { Loader2, Pencil, Plus, Shield } from 'lucide-react';

function RoleRow({ role }: { role: RoleListItem }) {
  return (
    <tr className="border-b border-border last:border-0 hover:bg-muted/30 transition-colors">
      <td className="px-5 py-3.5">
        <div className="flex items-center gap-2">
          {role.isSystem && (
            <span className="inline-flex" aria-label="Systemrolle">
              <Shield className="h-4 w-4 text-muted-foreground" aria-hidden />
            </span>
          )}
          <div>
            <span className="font-medium">{role.name}</span>
            {role.description && (
              <div className="text-xs text-muted-foreground mt-0.5">{role.description}</div>
            )}
          </div>
        </div>
      </td>
      <td className="px-5 py-3.5 text-muted-foreground tabular-nums">{role.groupCount}</td>
      <td className="px-5 py-3.5 text-right w-20">
        <Link to="/admin/roles/$roleId" params={{ roleId: role.id }}>
          <Button size="icon" variant="ghost" className="h-8 w-8" aria-label={`${role.name} bearbeiten`}>
            <Pencil className="h-4 w-4" />
          </Button>
        </Link>
      </td>
    </tr>
  );
}

export function AdminRolesPage() {
  const [createOpen, setCreateOpen] = useState(false);
  const [newName, setNewName] = useState('');
  const [newDescription, setNewDescription] = useState('');
  const queryClient = useQueryClient();

  const { data: roles, isLoading } = useQuery({
    queryKey: ['admin', 'roles'],
    queryFn: fetchRoles,
  });

  const createMutation = useMutation({
    mutationFn: () => createRole(newName.trim(), newDescription.trim() || undefined),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'roles'] });
      setCreateOpen(false);
      setNewName('');
      setNewDescription('');
    },
  });

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader
          title="Rollen und Berechtigungen"
          action={
            <Dialog open={createOpen} onOpenChange={setCreateOpen}>
              <DialogTrigger asChild>
                <Button>
                  <Plus className="mr-2 h-4 w-4" />
                  Neue Rolle
                </Button>
              </DialogTrigger>
              <DialogContent className="sm:max-w-md">
                <DialogHeader>
                  <DialogTitle>Rolle erstellen</DialogTitle>
                  <DialogDescription>
                    Lege eine neue Rolle an. Berechtigungen kannst du danach zuweisen.
                  </DialogDescription>
                </DialogHeader>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const n = newName.trim();
                    if (n) {
                      createMutation.mutate();
                    }
                  }}
                  className="space-y-4"
                >
                  <div>
                    <Label htmlFor="role-name">Name</Label>
                    <Input
                      id="role-name"
                      value={newName}
                      onChange={(e) => setNewName(e.target.value)}
                      required
                    />
                  </div>
                  <div>
                    <Label htmlFor="role-description">Beschreibung (optional)</Label>
                    <Input
                      id="role-description"
                      value={newDescription}
                      onChange={(e) => setNewDescription(e.target.value)}
                    />
                  </div>
                  <div className="flex justify-end gap-2">
                    <DialogClose asChild>
                      <Button type="button" variant="outline">
                        Abbrechen
                      </Button>
                    </DialogClose>
                    <Button type="submit" disabled={!newName.trim() || createMutation.isPending}>
                      {createMutation.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                      Erstellen
                    </Button>
                  </div>
                </form>
              </DialogContent>
            </Dialog>
          }
        />

        {isLoading && (
          <div className="flex items-center justify-center gap-2 py-12">
            <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
            <span className="text-sm text-muted-foreground">Rollen werden geladen...</span>
          </div>
        )}

        {!isLoading && roles && (
          <Card className="overflow-hidden">
            <CardContent className="p-0">
              <table className="w-full text-sm">
                <thead>
                  <tr className="border-b border-border bg-muted/40">
                    <th className="px-5 py-3 text-left font-medium">Rolle</th>
                    <th
                      className="px-5 py-3 text-left font-medium"
                      title="Gruppen, denen diese Rolle zugewiesen ist (group_roles)"
                    >
                      Gruppen
                    </th>
                    <th className="px-5 py-3 text-right font-medium w-20">Aktionen</th>
                  </tr>
                </thead>
                <tbody>
                  {roles.map((r) => (
                    <RoleRow key={r.id} role={r} />
                  ))}
                </tbody>
              </table>
            </CardContent>
          </Card>
        )}
      </div>
    </AppLayout>
  );
}
