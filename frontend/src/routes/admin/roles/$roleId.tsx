import { useEffect, useMemo, useState } from 'react';
import { Link, useParams } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { Card, CardContent } from '@/components/ui/card';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import {
  fetchRoles,
  fetchGroups,
  fetchPermissions,
  updateRole,
  addRolePermission,
  removeRolePermission,
} from '@/lib/admin-api';
import { fetchMe } from '@/lib/auth';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { cn } from '@/lib/utils';
import { ArrowLeft, Loader2 } from 'lucide-react';
import type { PermissionListItem } from '@/lib/admin-api';

export function AdminRoleDetailPage() {
  const params = useParams({ strict: false });
  const roleId = params?.roleId ?? '';
  const queryClient = useQueryClient();

  const [name, setName] = useState('');
  const [description, setDescription] = useState('');

  const { data: currentUser } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
  });

  const { data: role, isLoading } = useQuery({
    queryKey: ['admin', 'roles'],
    queryFn: fetchRoles,
    select: (roles) => roles.find((r) => r.id === roleId),
    enabled: !!roleId,
  });

  const { data: permissions } = useQuery({
    queryKey: ['admin', 'permissions'],
    queryFn: fetchPermissions,
  });

  const { data: allGroups, isLoading: groupsLoading } = useQuery({
    queryKey: ['admin', 'groups'],
    queryFn: fetchGroups,
    enabled: !!roleId,
  });

  const attachedGroups = useMemo(() => {
    if (!role || !allGroups) return [];
    return allGroups
      .filter((g) => g.roles.includes(role.name))
      .sort((a, b) => a.name.localeCompare(b.name));
  }, [role, allGroups]);

  useEffect(() => {
    if (role) {
      setName(role.name);
      setDescription(role.description ?? '');
    }
  }, [role]);

  const updateMutation = useMutation({
    mutationFn: (data: { name?: string; description?: string }) => updateRole(roleId, data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'roles'] });
    },
  });

  const addPermissionMutation = useMutation({
    mutationFn: (permission: string) => addRolePermission(roleId, permission),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'roles'] });
    },
  });

  const removePermissionMutation = useMutation({
    mutationFn: (permission: string) => removeRolePermission(roleId, permission),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'roles'] });
    },
  });

  const canEditRole =
    (currentUser?.permissions?.includes('roles:update') ?? false) &&
    (!role?.isSystem || currentUser?.roles?.includes('admin'));
  const canManagePermissions =
    (currentUser?.permissions?.includes('roles:manage_permissions') ?? false) &&
    (!role?.isSystem || currentUser?.roles?.includes('admin'));

  const permissionGroups = useMemo(() => {
    if (!permissions) return [];
    const groups = new Map<string, PermissionListItem[]>();
    for (const p of permissions) {
      const prefix = p.name.includes(':') ? p.name.split(':')[0] : 'other';
      const list = groups.get(prefix) ?? [];
      list.push(p);
      groups.set(prefix, list);
    }
    return Array.from(groups.entries()).sort(([a], [b]) => a.localeCompare(b));
  }, [permissions]);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!canEditRole || !name.trim()) return;
    updateMutation.mutate({
      name: name.trim(),
      description: description.trim() || undefined,
    });
  };

  if (isLoading || !role) {
    return (
      <AppLayout>
        <div className="flex items-center justify-center gap-2 py-12">
          {isLoading ? (
            <>
              <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
              <span className="text-sm text-muted-foreground">Rolle wird geladen...</span>
            </>
          ) : (
            <div className="text-center">
              <p className="text-muted-foreground">Rolle nicht gefunden.</p>
              <Link
                to="/admin/roles"
                className="mt-2 inline-flex items-center gap-1 text-sm text-primary hover:underline"
              >
                <ArrowLeft className="h-4 w-4" />
                Zurück zu Rollen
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
        <PageHeader title="Rolle bearbeiten" />

        <form onSubmit={handleSubmit}>
          <div className="grid gap-8 lg:grid-cols-12">
            <div className="space-y-4 lg:col-span-8">
              <Card>
                <CardContent className="p-6 space-y-4">
                  <div className="flex items-center gap-2">
                    <h2 className="font-medium">Details</h2>
                    {role.isSystem && <Badge variant="secondary">System</Badge>}
                  </div>
                  <div>
                    <Label htmlFor="role-name">Name</Label>
                    <Input
                      id="role-name"
                      value={name}
                      onChange={(e) => setName(e.target.value)}
                      readOnly={!canEditRole}
                      className={!canEditRole ? 'bg-muted/50 cursor-not-allowed' : undefined}
                    />
                  </div>
                  <div>
                    <Label htmlFor="role-description">Beschreibung (optional)</Label>
                    <Input
                      id="role-description"
                      value={description}
                      onChange={(e) => setDescription(e.target.value)}
                      readOnly={!canEditRole}
                      className={!canEditRole ? 'bg-muted/50 cursor-not-allowed' : undefined}
                    />
                  </div>
                </CardContent>
              </Card>
              {canEditRole && (
                <Button type="submit" disabled={!name.trim() || updateMutation.isPending}>
                  {updateMutation.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                  Änderungen speichern
                </Button>
              )}

              <Card>
                <CardContent className="p-6 space-y-6">
                  <h2 className="font-medium">Berechtigungen</h2>
                  {!permissions?.length ? (
                    <span className="text-sm text-muted-foreground">Keine Berechtigungen verfügbar</span>
                  ) : (
                    <div className="space-y-6">
                      {permissionGroups.map(([groupName, perms]) => (
                        <div key={groupName}>
                          <h3 className="text-sm font-medium text-muted-foreground capitalize mb-3">
                            {groupName}
                          </h3>
                          <div className="space-y-2">
                            {perms.map((perm) => {
                              const checked = role.permissions.includes(perm.name);
                              const toggle = () => {
                                if (!canManagePermissions) return;
                                checked
                                  ? removePermissionMutation.mutate(perm.name)
                                  : addPermissionMutation.mutate(perm.name);
                              };
                              const disabled = !canManagePermissions;
                              return (
                                <label
                                  key={perm.id}
                                  className={cn(
                                    'flex items-start gap-3 rounded-lg px-3 py-2 text-sm transition-colors',
                                    !disabled && 'cursor-pointer hover:bg-muted/50 focus-within:ring-2 focus-within:ring-ring',
                                    disabled && 'cursor-not-allowed opacity-90'
                                  )}
                                  title={perm.description ?? undefined}
                                >
                                  <input
                                    type="checkbox"
                                    checked={checked}
                                    onChange={toggle}
                                    disabled={disabled}
                                    className="mt-0.5 h-4 w-4 shrink-0 rounded border-input accent-primary"
                                  />
                                  <div className="min-w-0">
                                    <span className="font-medium">{perm.name}</span>
                                    {perm.description && (
                                      <p className="text-muted-foreground text-xs mt-0.5">
                                        {perm.description}
                                      </p>
                                    )}
                                  </div>
                                </label>
                              );
                            })}
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </CardContent>
              </Card>
            </div>

            <div className="space-y-6 lg:col-span-4">
              <Card>
                <CardContent className="p-6 space-y-3">
                  <h2 className="font-medium">Verwendung</h2>
                  <p className="text-xs text-muted-foreground">Gruppen mit dieser Rolle</p>
                  {groupsLoading ? (
                    <div className="flex items-center gap-2 py-2 text-sm text-muted-foreground">
                      <Loader2 className="h-4 w-4 animate-spin" />
                      Gruppen werden geladen...
                    </div>
                  ) : attachedGroups.length === 0 ? (
                    <p className="text-sm text-muted-foreground">Keiner Gruppe zugewiesen.</p>
                  ) : (
                    <ul className="space-y-1.5">
                      {attachedGroups.map((g) => (
                        <li key={g.id}>
                          <Link
                            to="/admin/groups/$groupId"
                            params={{ groupId: g.id }}
                            className="text-sm font-medium text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded"
                          >
                            {g.name}
                          </Link>
                          {g.isSystem && (
                            <span className="ml-2 align-middle"><Badge variant="secondary">System</Badge></span>
                          )}
                        </li>
                      ))}
                    </ul>
                  )}
                </CardContent>
              </Card>
            </div>
          </div>
        </form>
      </div>
    </AppLayout>
  );
}
