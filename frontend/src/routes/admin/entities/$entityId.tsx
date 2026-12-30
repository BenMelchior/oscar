import { useEffect, useState } from 'react';
import { Link, useParams } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { AdminUserSuggestInput } from '@/components/admin/AdminSuggestInputs';
import { Card, CardContent } from '@/components/ui/card';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import {
  fetchEntityUsers,
  addEntityUser,
  removeEntityUser,
  fetchEntities,
  fetchUsers,
  updateEntity,
  deleteEntity,
  setPrimaryEntity,
} from '@/lib/admin-api';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, Loader2, Star, Trash2 } from 'lucide-react';
import { Badge } from '@/components/ui/badge';

export function AdminEntityDetailPage() {
  const params = useParams({ strict: false });
  const entityId = params?.entityId ?? '';
  const [entityName, setEntityName] = useState('');

  const queryClient = useQueryClient();

  const { data: entity, isLoading: entitiesLoading } = useQuery({
    queryKey: ['admin', 'entities'],
    queryFn: fetchEntities,
    select: (entities) => entities.find((e) => e.id === entityId),
    enabled: !!entityId,
  });

  const { data: entityUsers, isLoading: usersLoading } = useQuery({
    queryKey: ['admin', 'entity-users', entityId],
    queryFn: () => fetchEntityUsers(entityId),
    enabled: !!entityId,
  });

  const { data: allUsers } = useQuery({
    queryKey: ['admin', 'users'],
    queryFn: fetchUsers,
  });

  useEffect(() => {
    if (entity) {
      setEntityName(entity.name);
    }
  }, [entity]);

  const addMutation = useMutation({
    mutationFn: (userId: string) => addEntityUser(entityId, userId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'entity-users', entityId] });
      queryClient.invalidateQueries({ queryKey: ['admin', 'entities'] });
    },
  });

  const removeMutation = useMutation({
    mutationFn: (userId: string) => removeEntityUser(entityId, userId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'entity-users', entityId] });
      queryClient.invalidateQueries({ queryKey: ['admin', 'entities'] });
    },
  });

  const updateEntityMutation = useMutation({
    mutationFn: () => updateEntity(entityId, entityName.trim()),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'entities'] });
    },
  });

  const setPrimaryMutation = useMutation({
    mutationFn: () => setPrimaryEntity(entityId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'entities'] });
    },
  });

  const deleteEntityMutation = useMutation({
    mutationFn: () => deleteEntity(entityId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'entities'] });
      window.location.href = '/admin/entities';
    },
  });

  const availableUsers =
    allUsers?.filter((u) => !entityUsers?.some((eu) => eu.id === u.id)) ?? [];

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (entityName.trim()) {
      updateEntityMutation.mutate();
    }
  };

  const memberCount =
    entityUsers != null ? entityUsers.length : (entity?.userCount ?? 0);

  if (entitiesLoading) {
    return (
      <AppLayout>
        <div className="flex items-center justify-center gap-2 py-12">
          <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
          <span className="text-sm text-muted-foreground">Einheit wird geladen...</span>
        </div>
      </AppLayout>
    );
  }

  if (!entity) {
    return (
      <AppLayout>
        <div className="flex items-center justify-center gap-2 py-12">
          <div className="text-center">
            <p className="text-muted-foreground">Einheit nicht gefunden.</p>
            <Link
              to="/admin/entities"
              className="mt-2 inline-flex items-center gap-1 text-sm text-primary hover:underline"
            >
              <ArrowLeft className="h-4 w-4" />
              Zurück zu Einheiten
            </Link>
          </div>
        </div>
      </AppLayout>
    );
  }

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader title="Einheit bearbeiten" />

        <form onSubmit={handleSubmit}>
          <div className="grid gap-8 lg:grid-cols-12">
            <div className="space-y-4 lg:col-span-8">
              <Card>
                <CardContent className="p-6 space-y-4">
                  <div className="flex items-center gap-2">
                    <h2 className="font-medium">Details</h2>
                    <Badge variant={entity.isPrimary ? 'warning' : 'secondary'}>
                      {entity.isPrimary ? 'Primär' : 'Nicht primär'}
                    </Badge>
                  </div>
                  <div>
                    <Label htmlFor="entity-name">Name</Label>
                    <Input
                      id="entity-name"
                      value={entityName}
                      onChange={(e) => setEntityName(e.target.value)}
                    />
                  </div>
                </CardContent>
              </Card>
              <div className="flex flex-wrap items-center gap-2">
                <Button type="submit" disabled={!entityName.trim() || updateEntityMutation.isPending}>
                  {updateEntityMutation.isPending && (
                    <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                  )}
                  Änderungen speichern
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  onClick={() => !entity.isPrimary && setPrimaryMutation.mutate()}
                  disabled={entity.isPrimary || setPrimaryMutation.isPending}
                >
                  {setPrimaryMutation.isPending ? (
                    <Loader2 className="h-4 w-4 animate-spin" />
                  ) : (
                    <Star className={`h-4 w-4 mr-2 ${entity.isPrimary ? 'fill-current' : ''}`} />
                  )}
                  {entity.isPrimary ? 'Primäre Einheit' : 'Als primär setzen'}
                </Button>
                <Button
                  type="button"
                  variant="destructive"
                  onClick={() => {
                    if (
                      window.confirm(
                        `Einheit "${entity.name}" wirklich löschen? Alle Benutzerzuweisungen werden entfernt.`
                      )
                    ) {
                      deleteEntityMutation.mutate();
                    }
                  }}
                  disabled={deleteEntityMutation.isPending}
                >
                  <Trash2 className="h-4 w-4 mr-2" />
                  Einheit löschen
                </Button>
              </div>

              <Card>
                <CardContent className="p-6 space-y-4">
                  <h2 className="font-medium">Mitglieder</h2>
                  <div className="space-y-1.5">
                    <Label htmlFor="entity-add-user" className="text-xs text-muted-foreground">
                      Mitglied hinzufügen
                    </Label>
                    <AdminUserSuggestInput
                      id="entity-add-user"
                      users={availableUsers}
                      onPick={(uid) => addMutation.mutate(uid)}
                      disabled={availableUsers.length === 0 || addMutation.isPending}
                      placeholder={
                        availableUsers.length === 0
                          ? 'Alle Benutzer sind bereits dieser Einheit zugewiesen'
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
                  {!usersLoading && entityUsers && entityUsers.length === 0 && (
                    <p className="text-sm text-muted-foreground py-2">Noch keine Benutzer zugewiesen.</p>
                  )}
                  {!usersLoading && entityUsers && entityUsers.length > 0 && (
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
                          {entityUsers.map((u) => (
                            <tr
                              key={u.id}
                              className="border-b border-border last:border-0 hover:bg-muted/30"
                            >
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
                  <h2 className="font-medium">Zusammenfassung</h2>
                  <p className="text-sm text-muted-foreground">
                    <span className="font-medium text-foreground">{memberCount}</span>{' '}
                    {memberCount === 1 ? 'Benutzer ist' : 'Benutzer sind'} dieser Einheit zugewiesen.
                  </p>
                  {entity.isPrimary && (
                    <p className="text-xs text-muted-foreground">
                      Dies ist die primäre Einheit der Dienststelle (Default-Wert, wenn eine Einheit
                      erforderlich ist).
                    </p>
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
