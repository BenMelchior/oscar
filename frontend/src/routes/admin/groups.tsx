import { useMemo, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { Card, CardContent } from '@/components/ui/card';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Badge } from '@/components/ui/badge';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog';
import { fetchGroups, createGroup, type GroupListItem } from '@/lib/admin-api';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { ChevronRight, Loader2, Pencil, Plus } from 'lucide-react';

type TreeNode = { group: GroupListItem; children: TreeNode[] };

function buildGroupTree(groups: GroupListItem[]): TreeNode[] {
  const children = new Map<string | 'root', GroupListItem[]>();
  for (const g of groups) {
    const key = g.parentId ?? 'root';
    if (!children.has(key)) children.set(key, []);
    children.get(key)!.push(g);
  }
  for (const [, arr] of children) {
    arr.sort((a, b) => a.name.localeCompare(b.name));
  }
  function walk(parentKey: string | 'root'): TreeNode[] {
    return (children.get(parentKey) ?? []).map((group) => ({
      group,
      children: walk(group.id),
    }));
  }
  return walk('root');
}

/** Flatten tree for parent select: indented labels */
function flattenTreeForSelect(nodes: TreeNode[], depth = 0): { id: string; label: string }[] {
  const pad = '— '.repeat(depth);
  const out: { id: string; label: string }[] = [];
  for (const { group, children } of nodes) {
    out.push({ id: group.id, label: `${pad}${group.name}` });
    out.push(...flattenTreeForSelect(children, depth + 1));
  }
  return out;
}

function GroupRow({
  node,
  depth,
}: {
  node: TreeNode;
  depth: number;
}) {
  const { group } = node;
  return (
    <>
      <tr className="border-b border-border last:border-0 hover:bg-muted/30 transition-colors">
        <td className="px-5 py-3.5">
          <div style={{ paddingLeft: depth * 16 }} className="flex items-start gap-1">
            {depth > 0 ? (
              <ChevronRight className="h-4 w-4 shrink-0 text-muted-foreground mt-0.5" aria-hidden />
            ) : null}
            <div>
              <span className="font-medium inline-flex items-center gap-2 flex-wrap">
                {group.name}
                {group.isSystem && <Badge variant="secondary">System</Badge>}
              </span>
              {group.description && (
                <div className="text-xs text-muted-foreground mt-0.5">{group.description}</div>
              )}
            </div>
          </div>
        </td>
        <td className="px-5 py-3.5 text-muted-foreground">{group.userCount}</td>
        <td className="px-5 py-3.5 text-muted-foreground text-center">{group.childCount}</td>
        <td className="px-5 py-3.5 text-right w-20">
          <Link to="/admin/groups/$groupId" params={{ groupId: group.id }}>
          <Button size="icon" variant="ghost" className="h-8 w-8" aria-label={`${group.name} bearbeiten`}>
              <Pencil className="h-4 w-4" />
            </Button>
          </Link>
        </td>
      </tr>
      {node.children.map((ch) => (
        <GroupRow key={ch.group.id} node={ch} depth={depth + 1} />
      ))}
    </>
  );
}

export function AdminGroupsPage() {
  const [createOpen, setCreateOpen] = useState(false);
  const [newName, setNewName] = useState('');
  const [newDescription, setNewDescription] = useState('');
  const [newParentId, setNewParentId] = useState<string>('');
  const queryClient = useQueryClient();

  const { data: groups, isLoading } = useQuery({
    queryKey: ['admin', 'groups'],
    queryFn: fetchGroups,
  });

  const tree = useMemo(() => (groups ? buildGroupTree(groups) : []), [groups]);
  const parentSelectOptions = useMemo(() => flattenTreeForSelect(tree), [tree]);

  const createMutation = useMutation({
    mutationFn: () =>
      createGroup(
        newName.trim(),
        newDescription.trim() || undefined,
        newParentId ? newParentId : null
      ),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'groups'] });
      setCreateOpen(false);
      setNewName('');
      setNewDescription('');
      setNewParentId('');
    },
  });

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader
          title="Gruppen"
          action={
            <Dialog open={createOpen} onOpenChange={setCreateOpen}>
              <DialogTrigger asChild>
                <Button>
                  <Plus className="mr-2 h-4 w-4" />
                  Neue Gruppe
                </Button>
              </DialogTrigger>
              <DialogContent className="sm:max-w-md">
                <DialogHeader>
                  <DialogTitle>Gruppe erstellen</DialogTitle>
                  <DialogDescription>
                    Lege eine Hauptgruppe an oder wähle eine übergeordnete Gruppe.
                  </DialogDescription>
                </DialogHeader>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const n = newName.trim();
                    if (n) createMutation.mutate();
                  }}
                  className="space-y-4"
                >
                  <div>
                    <Label htmlFor="group-parent">Übergeordnete Gruppe (optional)</Label>
                    <select
                      id="group-parent"
                      className="mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                      value={newParentId}
                      onChange={(e) => setNewParentId(e.target.value)}
                    >
                      <option value="">Oberste Ebene (kein Parent)</option>
                      {parentSelectOptions.map((o) => (
                        <option key={o.id} value={o.id}>
                          {o.label}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <Label htmlFor="group-name">Name</Label>
                    <Input
                      id="group-name"
                      value={newName}
                      onChange={(e) => setNewName(e.target.value)}
                      required
                    />
                  </div>
                  <div>
                    <Label htmlFor="group-description">Beschreibung (optional)</Label>
                    <Input
                      id="group-description"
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
            <span className="text-sm text-muted-foreground">Gruppen werden geladen...</span>
          </div>
        )}

        {!isLoading && groups && (
          <Card className="overflow-hidden">
            <CardContent className="p-0">
              <div className="px-4 py-2 text-xs text-muted-foreground sm:hidden">Horizontal wischen für Tabelleninhalte</div>
              <div className="overflow-x-auto">
              <table className="w-full min-w-[700px] text-sm">
                <thead>
                  <tr className="border-b border-border bg-muted/40">
                    <th className="px-5 py-3 text-left font-medium">Gruppe</th>
                    <th className="px-5 py-3 text-left font-medium">Benutzer</th>
                    <th className="px-5 py-3 text-left font-medium w-24">Untergruppen</th>
                    <th className="px-5 py-3 text-right font-medium w-20">Aktionen</th>
                  </tr>
                </thead>
                <tbody>
                  {tree.map((n) => (
                    <GroupRow key={n.group.id} node={n} depth={0} />
                  ))}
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
