import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AppLayout } from "@/components/AppLayout";
import { PageHeader } from "@/components/PageHeader";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import {
  activityKeys,
  createActivityCategory,
  deleteActivityCategory,
  fetchActivityCategories,
  updateActivityCategory,
  type ActivityCategory,
} from "@/lib/activities-api";
import { ArrowDown, ArrowUp, Loader2, Pencil, Trash2 } from "lucide-react";

export function AdminActivityCategoriesPage() {
  const queryClient = useQueryClient();
  const [createOpen, setCreateOpen] = useState(false);
  const [createName, setCreateName] = useState("");
  const [editCategory, setEditCategory] = useState<ActivityCategory | null>(
    null,
  );
  const [deleteCategory, setDeleteCategory] = useState<ActivityCategory | null>(
    null,
  );
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const [rowError, setRowError] = useState<string | null>(null);

  const { data: categories = [], isLoading } = useQuery({
    queryKey: activityKeys.categories,
    queryFn: fetchActivityCategories,
  });
  const invalidate = () =>
    queryClient.invalidateQueries({ queryKey: activityKeys.categories });

  const createMutation = useMutation({
    mutationFn: () => createActivityCategory({ name: createName }),
    onSuccess: () => {
      setCreateName("");
      setCreateOpen(false);
      invalidate();
    },
  });

  const toggleMutation = useMutation({
    mutationFn: ({ id, isActive }: { id: string; isActive: boolean }) =>
      updateActivityCategory(id, { isActive }),
    onSuccess: () => {
      setRowError(null);
      invalidate();
    },
    onError: (err: Error) => setRowError(err.message),
  });

  const reorderMutation = useMutation({
    mutationFn: ({ id, sortOrder }: { id: string; sortOrder: number }) =>
      updateActivityCategory(id, { sortOrder }),
    onSuccess: () => {
      setRowError(null);
      invalidate();
    },
    onError: (err: Error) => setRowError(err.message),
  });

  const deleteMutation = useMutation({
    mutationFn: () => {
      if (!deleteCategory) throw new Error("Keine Kategorie ausgewählt");
      return deleteActivityCategory(deleteCategory.id);
    },
    onSuccess: () => {
      setDeleteCategory(null);
      setDeleteError(null);
      invalidate();
    },
    onError: (err: Error) => setDeleteError(err.message),
  });

  const closeDeleteDialog = (open: boolean) => {
    if (!open) {
      setDeleteCategory(null);
      setDeleteError(null);
    }
  };

  /** Swap sort orders with the neighbour; equal orders get spread first. */
  const move = (index: number, direction: -1 | 1) => {
    const target = index + direction;
    if (target < 0 || target >= categories.length) return;
    const a = categories[index];
    const b = categories[target];
    if (a.sortOrder === b.sortOrder) {
      reorderMutation.mutate({ id: a.id, sortOrder: b.sortOrder + direction });
      return;
    }
    reorderMutation.mutate({ id: a.id, sortOrder: b.sortOrder });
    reorderMutation.mutate({ id: b.id, sortOrder: a.sortOrder });
  };

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Aktivitätskategorien"
          action={
            <Dialog open={createOpen} onOpenChange={setCreateOpen}>
              <DialogTrigger asChild>
                <Button>Neue Kategorie</Button>
              </DialogTrigger>
              <DialogContent>
                <DialogHeader>
                  <DialogTitle>Kategorie erstellen</DialogTitle>
                </DialogHeader>
                <form
                  className="space-y-3"
                  onSubmit={(e) => {
                    e.preventDefault();
                    createMutation.mutate();
                  }}
                >
                  <Input
                    value={createName}
                    onChange={(e) => setCreateName(e.target.value)}
                    placeholder="Name (z.B. Schulung)"
                    maxLength={100}
                  />
                  {createMutation.error instanceof Error ? (
                    <p className="text-sm text-destructive" role="alert">
                      {createMutation.error.message}
                    </p>
                  ) : null}
                  <Button
                    type="submit"
                    disabled={!createName.trim() || createMutation.isPending}
                  >
                    {createMutation.isPending && (
                      <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                    )}
                    Speichern
                  </Button>
                </form>
              </DialogContent>
            </Dialog>
          }
        />

        {rowError ? (
          <p className="text-sm text-destructive" role="alert">
            {rowError}
          </p>
        ) : null}

        <Card className="overflow-hidden">
          <CardContent className="p-0 overflow-x-auto">
            <table className="w-full text-sm">
              <thead className="bg-muted/50">
                <tr>
                  <th className="px-4 py-3 text-left font-medium">
                    Reihenfolge
                  </th>
                  <th className="px-4 py-3 text-left font-medium">Name</th>
                  <th className="px-4 py-3 text-left font-medium">Aktiv</th>
                  <th className="px-4 py-3 text-right font-medium">Aktionen</th>
                </tr>
              </thead>
              <tbody>
                {isLoading ? (
                  <tr>
                    <td className="px-4 py-6 text-muted-foreground" colSpan={4}>
                      Lade Kategorien...
                    </td>
                  </tr>
                ) : categories.length === 0 ? (
                  <tr>
                    <td className="px-4 py-6 text-muted-foreground" colSpan={4}>
                      Keine Kategorien vorhanden.
                    </td>
                  </tr>
                ) : (
                  categories.map((category, index) => (
                    <tr
                      key={category.id}
                      className="border-t hover:bg-muted/20"
                    >
                      <td className="px-4 py-3">
                        <div className="flex items-center gap-1">
                          <Button
                            size="icon"
                            variant="ghost"
                            className="h-8 w-8"
                            aria-label={`${category.name} nach oben`}
                            disabled={index === 0 || reorderMutation.isPending}
                            onClick={() => move(index, -1)}
                          >
                            <ArrowUp className="h-4 w-4" />
                          </Button>
                          <Button
                            size="icon"
                            variant="ghost"
                            className="h-8 w-8"
                            aria-label={`${category.name} nach unten`}
                            disabled={
                              index === categories.length - 1 ||
                              reorderMutation.isPending
                            }
                            onClick={() => move(index, 1)}
                          >
                            <ArrowDown className="h-4 w-4" />
                          </Button>
                        </div>
                      </td>
                      <td className="px-4 py-3 font-medium">
                        {category.name}
                        {!category.isActive ? (
                          <Badge variant="secondary" className="ml-2">
                            Deaktiviert
                          </Badge>
                        ) : null}
                      </td>
                      <td className="px-4 py-3">
                        <Switch
                          checked={category.isActive}
                          aria-label={`${category.name} ${category.isActive ? "deaktivieren" : "aktivieren"}`}
                          disabled={toggleMutation.isPending}
                          onCheckedChange={(checked) =>
                            toggleMutation.mutate({
                              id: category.id,
                              isActive: checked,
                            })
                          }
                        />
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
                          className="h-8 w-8"
                          aria-label={`${category.name} löschen`}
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

        {editCategory ? (
          <EditCategoryDialog
            key={editCategory.id}
            category={editCategory}
            onClose={() => setEditCategory(null)}
          />
        ) : null}

        <Dialog open={!!deleteCategory} onOpenChange={closeDeleteDialog}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Kategorie löschen</DialogTitle>
              <DialogDescription>
                {deleteCategory ? (
                  <>
                    Soll die Kategorie &quot;{deleteCategory.name}&quot;
                    wirklich gelöscht werden? Kategorien, die bereits von
                    Aktivitäten verwendet werden, können nur deaktiviert werden.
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
              <Button
                variant="outline"
                onClick={() => closeDeleteDialog(false)}
              >
                Abbrechen
              </Button>
              <Button
                variant="destructive"
                disabled={deleteMutation.isPending}
                onClick={() => deleteMutation.mutate()}
              >
                {deleteMutation.isPending && (
                  <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                )}
                Löschen
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      </div>
    </AppLayout>
  );
}

function EditCategoryDialog({
  category,
  onClose,
}: {
  category: ActivityCategory;
  onClose: () => void;
}) {
  const queryClient = useQueryClient();
  const [name, setName] = useState(category.name);
  const updateMutation = useMutation({
    mutationFn: () => updateActivityCategory(category.id, { name }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: activityKeys.categories });
      queryClient.invalidateQueries({ queryKey: activityKeys.all });
      onClose();
    },
  });

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Kategorie bearbeiten</DialogTitle>
        </DialogHeader>
        <form
          className="space-y-3"
          onSubmit={(e) => {
            e.preventDefault();
            updateMutation.mutate();
          }}
        >
          <Input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Name"
            maxLength={100}
          />
          {updateMutation.error instanceof Error ? (
            <p className="text-sm text-destructive" role="alert">
              {updateMutation.error.message}
            </p>
          ) : null}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              Abbrechen
            </Button>
            <Button
              type="submit"
              disabled={!name.trim() || updateMutation.isPending}
            >
              {updateMutation.isPending && (
                <Loader2 className="mr-2 h-4 w-4 animate-spin" />
              )}
              Speichern
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
