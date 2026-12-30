import { useEffect, useMemo, useState } from 'react';
import { Link, useParams } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { Card, CardContent } from '@/components/ui/card';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import {
  fetchGroupUsers,
  addGroupUser,
  removeGroupUser,
  fetchGroups,
  fetchUsers,
  fetchRoles,
  updateGroup,
  deleteGroup,
  assignGroupRole,
  removeGroupRole,
} from '@/lib/admin-api';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import {
  AdminUserSuggestInput,
  AdminNameSuggestInput,
} from '@/components/admin/AdminSuggestInputs';
import { ArrowLeft, Loader2, Trash2 } from 'lucide-react';
import type { GroupListItem } from '@/lib/admin-api';

function collectDescendantIds(groups: GroupListItem[], rootId: string): Set<string> {
  const byParent = new Map<string, string[]>();
  for (const g of groups) {
    if (!g.parentId) continue;
    if (!byParent.has(g.parentId)) byParent.set(g.parentId, []);
    byParent.get(g.parentId)!.push(g.id);
  }
  const out = new Set<string>();
  const stack = [...(byParent.get(rootId) ?? [])];
  while (stack.length) {
    const id = stack.pop()!;
    out.add(id);
    for (const c of byParent.get(id) ?? []) stack.push(c);
  }
  return out;
}

export function AdminGroupDetailPage() {
  const params = useParams({ strict: false });
  const groupId = params?.groupId ?? '';
  const [groupName, setGroupName] = useState('');
  const [groupDescription, setGroupDescription] = useState('');
  const [parentIdEdit, setParentIdEdit] = useState<string | null>(null);

  const queryClient = useQueryClient();

  const { data: groups, isLoading: groupsLoading } = useQuery({
    queryKey: ['admin', 'groups'],
    queryFn: fetchGroups,
    enabled: !!groupId,
  });
  const group = groups?.find((g) => g.id === groupId);

  const { data: groupUsers, isLoading: usersLoading } = useQuery({
    queryKey: ['admin', 'group-users', groupId],
    queryFn: () => fetchGroupUsers(groupId),
    enabled: !!groupId,
  });

  const { data: allUsers } = useQuery({
    queryKey: ['admin', 'users'],
    queryFn: fetchUsers,
  });

  const { data: allRoles } = useQuery({
    queryKey: ['admin', 'roles'],
    queryFn: fetchRoles,
  });

  useEffect(() => {
    if (group) {
      setGroupName(group.name);
      setGroupDescription(group.description ?? '');
      setParentIdEdit(group.parentId);
    }
  }, [group]);

  const forbiddenParentIds = useMemo(() => {
    if (!groups || !groupId) return new Set<string>();
    const d = collectDescendantIds(groups, groupId);
    d.add(groupId);
    return d;
  }, [groups, groupId]);

  const parentOptions = useMemo(() => {
    if (!groups) return [];
    return groups.filter((g) => !forbiddenParentIds.has(g.id));
  }, [groups, forbiddenParentIds]);

  const addMutation = useMutation({
    mutationFn: (userId: string) => addGroupUser(groupId, userId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'group-users', groupId] });
      queryClient.invalidateQueries({ queryKey: ['admin', 'groups'] });
    },
  });

  const removeMutation = useMutation({
    mutationFn: (userId: string) => removeGroupUser(groupId, userId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'group-users', groupId] });
      queryClient.invalidateQueries({ queryKey: ['admin', 'groups'] });
    },
  });

  const updateGroupMutation = useMutation({
    mutationFn: () =>
      updateGroup(groupId, groupName.trim(), groupDescription.trim() || undefined, parentIdEdit),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'groups'] });
    },
  });

  const deleteGroupMutation = useMutation({
    mutationFn: () => deleteGroup(groupId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'groups'] });
      window.location.href = '/admin/groups';
    },
  });

  const assignGroupRoleMutation = useMutation({
    mutationFn: (role: string) => assignGroupRole(groupId, role),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'groups'] });
    },
  });

  const removeGroupRoleMutation = useMutation({
    mutationFn: (role: string) => removeGroupRole(groupId, role),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'groups'] });
      queryClient.invalidateQueries({ queryKey: ['admin', 'users'] });
    },
  });

  const availableUsers =
    allUsers?.filter((u) => !groupUsers?.some((gu) => gu.id === u.id)) ?? [];

  const availableRolesForGroup =
    allRoles?.filter((r) => !group?.roles.includes(r.name)) ?? [];

  const canRemoveRoleFromGroup = (roleName: string) => {
    if (!group?.isSystem) return true;
    if (group.name === 'Administratoren' && roleName === 'admin') return false;
    if (group.name === 'Mitglieder' && roleName === 'user') return false;
    return true;
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!group?.isSystem && groupName.trim()) {
      updateGroupMutation.mutate();
    }
  };

  const parentLink =
    group?.parentId && groups ? groups.find((g) => g.id === group.parentId) ?? null : null;

  if (groupsLoading) {
    return (
      <AppLayout>
        <div className="flex items-center justify-center gap-2 py-12">
          <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
          <span className="text-sm text-muted-foreground">Gruppe wird geladen...</span>
        </div>
      </AppLayout>
    );
  }

  if (!group) {
    return (
      <AppLayout>
        <div className="flex items-center justify-center gap-2 py-12">
          <div className="text-center">
            <p className="text-muted-foreground">Gruppe nicht gefunden.</p>
            <Link
              to="/admin/groups"
              className="mt-2 inline-flex items-center gap-1 text-sm text-primary hover:underline"
            >
              <ArrowLeft className="h-4 w-4" />
              Zurück zu Gruppen
            </Link>
          </div>
        </div>
      </AppLayout>
    );
  }

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader title="Gruppe bearbeiten" />

        <form onSubmit={handleSubmit}>
          <div className="grid gap-8 lg:grid-cols-12">
            <div className="space-y-4 lg:col-span-8">
              <Card>
                <CardContent className="p-6 space-y-4">
                  <div className="flex items-center gap-2">
                    <h2 className="font-medium">Details</h2>
                    {group.isSystem && (
                      <span className="rounded-full bg-muted px-2.5 py-0.5 text-xs font-medium text-muted-foreground">
                        System
                      </span>
                    )}
                  </div>
                  <div>
                    <Label htmlFor="group-name">Name</Label>
                    <Input
                      id="group-name"
                      value={groupName}
                      onChange={(e) => setGroupName(e.target.value)}
                      readOnly={group.isSystem}
                      className={group.isSystem ? 'bg-muted/50 cursor-not-allowed' : undefined}
                    />
                  </div>
                  <div>
                    <Label htmlFor="group-description">Beschreibung (optional)</Label>
                    <Input
                      id="group-description"
                      value={groupDescription}
                      onChange={(e) => setGroupDescription(e.target.value)}
                      readOnly={group.isSystem}
                      className={group.isSystem ? 'bg-muted/50 cursor-not-allowed' : undefined}
                    />
                  </div>
                  {!group.isSystem && (
                    <div>
                      <Label htmlFor="group-parent">Übergeordnete Gruppe</Label>
                      <p className="text-xs text-muted-foreground mt-1 mb-1.5">
                        Untergruppen verwenden dasselbe Rollenzuweisungsmodell; die Hierarchie dient der Organisation.
                      </p>
                      {parentLink && (
                        <p className="text-xs mb-2">
                          Aktueller Parent:{' '}
                          <Link
                            to="/admin/groups/$groupId"
                            params={{ groupId: parentLink.id }}
                            className="text-primary hover:underline"
                          >
                            {parentLink.name}
                          </Link>
                        </p>
                      )}
                      <select
                        id="group-parent"
                        className="flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                        value={parentIdEdit ?? ''}
                        onChange={(e) =>
                          setParentIdEdit(e.target.value === '' ? null : e.target.value)
                        }
                      >
                        <option value="">Oberste Ebene (kein Parent)</option>
                        {parentOptions
                          .slice()
                          .sort((a, b) => a.name.localeCompare(b.name))
                          .map((g) => (
                            <option key={g.id} value={g.id}>
                              {g.name}
                              {g.isSystem ? ' (system)' : ''}
                            </option>
                          ))}
                      </select>
                    </div>
                  )}
                </CardContent>
              </Card>
              {!group.isSystem && (
                <div className="flex flex-wrap items-center gap-2">
                  <Button type="submit" disabled={!groupName.trim() || updateGroupMutation.isPending}>
                    {updateGroupMutation.isPending && (
                      <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                    )}
                    Änderungen speichern
                  </Button>
                  <Button
                    type="button"
                    variant="destructive"
                    onClick={() => {
                      if (group.childCount > 0) return;
                      if (
                        window.confirm(
                          `Gruppe "${group.name}" wirklich löschen? Alle Benutzerzuweisungen werden entfernt.`
                        )
                      ) {
                        deleteGroupMutation.mutate();
                      }
                    }}
                    disabled={deleteGroupMutation.isPending || group.childCount > 0}
                    title={
                      group.childCount > 0
                        ? 'Vor dem Löschen Untergruppen entfernen oder verschieben'
                        : undefined
                    }
                  >
                    <Trash2 className="h-4 w-4 mr-2" />
                    Gruppe löschen
                  </Button>
                </div>
              )}

              <Card>
                <CardContent className="p-6 space-y-4">
                  <h2 className="font-medium">Mitglieder</h2>
                  <div className="space-y-1.5">
                    <Label htmlFor="add-member-search" className="text-xs text-muted-foreground">
                      Mitglied hinzufügen
                    </Label>
                    <AdminUserSuggestInput
                      id="add-member-search"
                      users={availableUsers}
                      onPick={(uid) => addMutation.mutate(uid)}
                      disabled={availableUsers.length === 0}
                      placeholder={
                        availableUsers.length === 0
                          ? 'Alle Benutzer sind bereits in dieser Gruppe'
                          : 'Nach Name, Kennung oder E-Mail suchen...'
                      }
                    />
                  </div>
                  {usersLoading && (
                    <div className="flex items-center justify-center gap-2 py-8">
                      <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
                      <span className="text-sm text-muted-foreground">Mitglieder werden geladen...</span>
                    </div>
                  )}
                  {!usersLoading && groupUsers && groupUsers.length === 0 && (
                    <p className="text-sm text-muted-foreground py-2">Noch keine Benutzer in dieser Gruppe.</p>
                  )}
                  {!usersLoading && groupUsers && groupUsers.length > 0 && (
                    <div className="overflow-hidden rounded-md border border-border">
                      <table className="w-full text-sm">
                        <thead>
                          <tr className="border-b border-border bg-muted/50">
                            <th className="px-4 py-2.5 text-left font-medium">Benutzer</th>
                            <th className="px-4 py-2.5 text-left font-medium">Handle</th>
                            <th className="px-4 py-2.5 text-left font-medium">Email</th>
                            <th className="px-4 py-2.5 text-right font-medium w-20">Aktionen</th>
                          </tr>
                        </thead>
                        <tbody>
                          {groupUsers.map((u) => (
                            <tr key={u.id} className="border-b border-border last:border-0 hover:bg-muted/30">
                              <td className="px-4 py-3 font-medium">{u.displayName || u.handle}</td>
                              <td className="px-4 py-3 text-muted-foreground">{u.handle}</td>
                              <td className="px-4 py-3">{u.email ?? '—'}</td>
                              <td className="px-4 py-3 text-right">
                                <Button
                                  type="button"
                                  size="sm"
                                  variant="destructive"
                                  onClick={() => removeMutation.mutate(u.id)}
                                >
                                  <Trash2 className="h-4 w-4" />
                                </Button>
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}
                </CardContent>
              </Card>
            </div>

            <div className="space-y-6 lg:col-span-4">
              <Card>
                <CardContent className="p-6 space-y-3">
                  <h2 className="font-medium">Rollen</h2>
                  <div className="space-y-1.5">
                    <Label htmlFor="add-role-search" className="text-xs text-muted-foreground">
                      Rolle hinzufügen
                    </Label>
                    <AdminNameSuggestInput
                      id="add-role-search"
                      options={availableRolesForGroup.map((r) => ({
                        value: r.name,
                        label: r.name,
                        hint: r.description ?? undefined,
                      }))}
                      onPick={(roleName) => assignGroupRoleMutation.mutate(roleName)}
                      disabled={availableRolesForGroup.length === 0}
                      placeholder={
                        availableRolesForGroup.length === 0
                          ? 'Alle Rollen sind bereits zugewiesen'
                          : 'Rollen nach Name suchen...'
                      }
                    />
                  </div>
                  <p className="text-xs text-muted-foreground">
                    Benutzer in dieser Gruppe erben diese Rollen und Berechtigungen.
                  </p>
                  <div className="flex flex-wrap gap-2">
                    {group.roles.length === 0 ? (
                      <span className="text-sm text-muted-foreground">Keine Rollen zugewiesen.</span>
                    ) : (
                      group.roles.map((r) => {
                        const removable = canRemoveRoleFromGroup(r);
                        return (
                          <span
                            key={r}
                            className="inline-flex items-center gap-1 rounded bg-muted px-2 py-1 text-sm"
                          >
                            {r}
                            {removable ? (
                              <button
                                type="button"
                                onClick={() => removeGroupRoleMutation.mutate(r)}
                                className="text-muted-foreground hover:text-destructive focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded"
                                aria-label={`${r} entfernen`}
                                disabled={removeGroupRoleMutation.isPending}
                              >
                                <Trash2 className="h-3 w-3" />
                              </button>
                            ) : null}
                          </span>
                        );
                      })
                    )}
                  </div>
                </CardContent>
              </Card>
            </div>
          </div>
        </form>
      </div>
    </AppLayout>
  );
}
