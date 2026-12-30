import { useEffect, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog';
import {
  createEvaluationPointCategory,
  deleteEvaluationPointCategory,
  fetchEvaluationPointCategories,
  updateEvaluationPointCategory,
  type EvaluationPointCategoryListItem,
} from '@/lib/admin-api';
import { Loader2, Pencil, Trash2 } from 'lucide-react';

export function KategorienPage() {
  const queryClient = useQueryClient();
  const [createOpen, setCreateOpen] = useState(false);
  const [createName, setCreateName] = useState('');
  const [editCategory, setEditCategory] = useState<EvaluationPointCategoryListItem | null>(null);
  const [editName, setEditName] = useState('');
  const [deleteCategory, setDeleteCategory] = useState<EvaluationPointCategoryListItem | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);

  const { data: categories = [], isLoading } = useQuery({
    queryKey: ['lehrrettungswache', 'categories'],
    queryFn: fetchEvaluationPointCategories,
  });

  useEffect(() => {
    if (!editCategory) return;
    setEditName(editCategory.name);
  }, [editCategory]);

  const createMutation = useMutation({
    mutationFn: () => createEvaluationPointCategory({ name: createName }),
    onSuccess: () => {
      setCreateName('');
      setCreateOpen(false);
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'categories'] });
    },
  });

  const updateMutation = useMutation({
    mutationFn: () => {
      if (!editCategory) throw new Error('Keine Kategorie ausgewählt');
      return updateEvaluationPointCategory(editCategory.id, { name: editName });
    },
    onSuccess: () => {
      setEditCategory(null);
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'categories'] });
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'evaluationPoints'] });
    },
  });

  const deleteMutation = useMutation({
    mutationFn: () => {
      if (!deleteCategory) throw new Error('Keine Kategorie ausgewählt');
      if (deleteCategory.evaluationPointCount > 0) {
        throw new Error(
          'Kategorie mit zugeordneten Bewertungspunkten kann nicht gelöscht werden.'
        );
      }
      return deleteEvaluationPointCategory(deleteCategory.id);
    },
    onSuccess: () => {
      setDeleteCategory(null);
      setDeleteError(null);
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'categories'] });
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'evaluationPoints'] });
    },
    onError: (err: Error) => {
      setDeleteError(err.message);
    },
  });

  const closeDeleteDialog = (open: boolean) => {
    if (!open) {
      setDeleteCategory(null);
      setDeleteError(null);
    }
  };

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Kategorien"
          action={
            <Dialog open={createOpen} onOpenChange={setCreateOpen}>
              <DialogTrigger asChild>
                <Button>Neue Kategorie</Button>
              </DialogTrigger>
              <DialogContent>
                <DialogHeader>
                  <DialogTitle>Kategorie erstellen</DialogTitle>
                </DialogHeader>
                <div className="space-y-3">
                  <Input
                    value={createName}
                    onChange={(e) => setCreateName(e.target.value)}
                    placeholder="Name (z.B. Airway)"
                  />
                  <Button
                    disabled={!createName.trim() || createMutation.isPending}
                    onClick={() => createMutation.mutate()}
                  >
                    {createMutation.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                    Speichern
                  </Button>
                </div>
              </DialogContent>
            </Dialog>
          }
        />

        <Card className="overflow-hidden">
          <CardContent className="p-0 overflow-x-auto">
            <table className="w-full text-sm">
              <thead className="bg-muted/50">
                <tr>
                  <th className="px-4 py-3 text-left font-medium">Name</th>
                  <th className="px-4 py-3 text-left font-medium">Bewertungspunkte</th>
                  <th className="px-4 py-3 text-right font-medium">Aktionen</th>
                </tr>
              </thead>
              <tbody>
                {isLoading ? (
                  <tr>
                    <td className="px-4 py-6 text-muted-foreground" colSpan={3}>
                      Lade Kategorien...
                    </td>
                  </tr>
                ) : categories.length === 0 ? (
                  <tr>
                    <td className="px-4 py-6 text-muted-foreground" colSpan={3}>
                      Keine Kategorien vorhanden.
                    </td>
                  </tr>
                ) : (
                  categories.map((category) => (
                    <tr key={category.id} className="border-t hover:bg-muted/20">
                      <td className="px-4 py-3 font-medium">{category.name}</td>
                      <td className="px-4 py-3 text-muted-foreground tabular-nums">
                        {category.evaluationPointCount}
                      </td>
                      <td className="px-4 py-3 text-right space-x-2">
                        <Button
                          size="icon"
                          variant="ghost"
                          className="h-8 w-8"
                          aria-label={`${category.name} bearbeiten`}
                          onClick={() => setEditCategory(category)}
                        >
                          <Pencil className="h-4 w-4" />
                        </Button>
                        <Button
                          size="icon"
                          variant="destructive"
                          className="h-8 w-8 disabled:opacity-40"
                          aria-label={`${category.name} löschen`}
                          disabled={category.evaluationPointCount > 0}
                          title={
                            category.evaluationPointCount > 0
                              ? 'Kategorie mit Bewertungspunkten kann nicht gelöscht werden'
                              : undefined
                          }
                          onClick={() => {
                            setDeleteError(null);
                            setDeleteCategory(category);
                          }}
                        >
                          <Trash2 className="h-4 w-4" />
                        </Button>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </CardContent>
        </Card>

        <Dialog open={!!editCategory} onOpenChange={(open) => !open && setEditCategory(null)}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Kategorie bearbeiten</DialogTitle>
            </DialogHeader>
            <Input
              value={editName}
              onChange={(e) => setEditName(e.target.value)}
              placeholder="Name"
            />
            <DialogFooter>
              <Button variant="outline" onClick={() => setEditCategory(null)}>
                Abbrechen
              </Button>
              <Button
                disabled={!editName.trim() || updateMutation.isPending}
                onClick={() => updateMutation.mutate()}
              >
                {updateMutation.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                Speichern
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>

        <Dialog open={!!deleteCategory} onOpenChange={closeDeleteDialog}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Kategorie löschen</DialogTitle>
              <DialogDescription>
                {deleteCategory && deleteCategory.evaluationPointCount > 0 ? (
                  <>
                    Die Kategorie &quot;{deleteCategory.name}&quot; ist {deleteCategory.evaluationPointCount}{' '}
                    Bewertungspunkt
                    {deleteCategory.evaluationPointCount === 1 ? '' : 'en'} zugeordnet und kann deshalb nicht
                    gelöscht werden. Entfernen Sie zuerst alle Bewertungspunkte aus dieser Kategorie.
                  </>
                ) : deleteCategory ? (
                  <>
                    Soll die Kategorie &quot;{deleteCategory.name}&quot; wirklich gelöscht werden? Diese Aktion
                    kann nicht rückgängig gemacht werden.
                  </>
                ) : null}
              </DialogDescription>
            </DialogHeader>
            {deleteError && (
              <p className="text-sm text-destructive" role="alert">
                {deleteError}
              </p>
            )}
            <DialogFooter>
              <Button variant="outline" onClick={() => closeDeleteDialog(false)}>
                {deleteCategory && deleteCategory.evaluationPointCount > 0 ? 'Schließen' : 'Abbrechen'}
              </Button>
              {deleteCategory && deleteCategory.evaluationPointCount === 0 && (
                <Button
                  variant="destructive"
                  disabled={deleteMutation.isPending}
                  onClick={() => deleteMutation.mutate()}
                >
                  {deleteMutation.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                  Löschen
                </Button>
              )}
            </DialogFooter>
          </DialogContent>
        </Dialog>
      </div>
    </AppLayout>
  );
}
