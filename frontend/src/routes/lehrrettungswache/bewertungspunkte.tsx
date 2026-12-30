import { useEffect, useMemo, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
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
  createEvaluationPoint,
  deleteEvaluationPoint,
  fetchEvaluationPointCategories,
  fetchEvaluationPoints,
  updateEvaluationPoint,
  type EvaluationPointListItem,
} from '@/lib/admin-api';
import { ArrowDown, ArrowUp, Loader2, Pencil, Search, Trash2 } from 'lucide-react';

type SortColumn = 'category' | 'name' | 'description';
type SortDirection = 'asc' | 'desc';

const selectClassName =
  'h-10 rounded-xl border border-input bg-background px-3 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background';

export function BewertungspunktePage() {
  const queryClient = useQueryClient();
  const [createOpen, setCreateOpen] = useState(false);
  const [createCategoryId, setCreateCategoryId] = useState('');
  const [createName, setCreateName] = useState('');
  const [createDescription, setCreateDescription] = useState('');
  const [editPoint, setEditPoint] = useState<EvaluationPointListItem | null>(null);
  const [editCategoryId, setEditCategoryId] = useState('');
  const [editName, setEditName] = useState('');
  const [editDescription, setEditDescription] = useState('');
  const [deletePoint, setDeletePoint] = useState<EvaluationPointListItem | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState('');
  const [categoryFilterId, setCategoryFilterId] = useState('');
  const [sortColumn, setSortColumn] = useState<SortColumn>('category');
  const [sortDirection, setSortDirection] = useState<SortDirection>('asc');

  const { data: categories = [] } = useQuery({
    queryKey: ['lehrrettungswache', 'categories'],
    queryFn: fetchEvaluationPointCategories,
  });
  const { data: points = [], isLoading } = useQuery({
    queryKey: ['lehrrettungswache', 'evaluationPoints'],
    queryFn: fetchEvaluationPoints,
  });

  useEffect(() => {
    if (!editPoint) return;
    setEditCategoryId(editPoint.categoryId);
    setEditName(editPoint.name);
    setEditDescription(editPoint.description ?? '');
  }, [editPoint]);

  const createMutation = useMutation({
    mutationFn: () =>
      createEvaluationPoint({
        categoryId: createCategoryId,
        name: createName,
        description: createDescription,
      }),
    onSuccess: () => {
      setCreateName('');
      setCreateDescription('');
      setCreateCategoryId('');
      setCreateOpen(false);
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'evaluationPoints'] });
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'categories'] });
    },
  });

  const updateMutation = useMutation({
    mutationFn: () => {
      if (!editPoint) throw new Error('Kein Bewertungspunkt ausgewählt');
      return updateEvaluationPoint(editPoint.id, {
        categoryId: editCategoryId,
        name: editName,
        description: editDescription,
      });
    },
    onSuccess: () => {
      setEditPoint(null);
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'evaluationPoints'] });
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'categories'] });
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'internshipPoints'] });
    },
  });

  const deleteMutation = useMutation({
    mutationFn: () => {
      if (!deletePoint) throw new Error('Kein Bewertungspunkt ausgewählt');
      if (deletePoint.internshipCount > 0) {
        throw new Error(
          'Bewertungspunkt mit zugeordneten Praktika kann nicht gelöscht werden.'
        );
      }
      return deleteEvaluationPoint(deletePoint.id);
    },
    onSuccess: () => {
      setDeletePoint(null);
      setDeleteError(null);
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'evaluationPoints'] });
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'categories'] });
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'internshipPoints'] });
    },
    onError: (err: Error) => {
      setDeleteError(err.message);
    },
  });

  const closeDeleteDialog = (open: boolean) => {
    if (!open) {
      setDeletePoint(null);
      setDeleteError(null);
    }
  };

  const toggleSort = (column: SortColumn) => {
    if (sortColumn === column) {
      setSortDirection((d) => (d === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortColumn(column);
      setSortDirection('asc');
    }
  };

  const displayedPoints = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const filtered = points.filter((point) => {
      if (categoryFilterId && point.categoryId !== categoryFilterId) return false;
      if (!q) return true;
      const haystack = [point.name, point.description ?? '', point.categoryName]
        .join(' ')
        .toLowerCase();
      return haystack.includes(q);
    });

    const direction = sortDirection === 'asc' ? 1 : -1;
    return [...filtered].sort((a, b) => {
      let primary = 0;
      switch (sortColumn) {
        case 'name':
          primary = a.name.localeCompare(b.name, 'de');
          break;
        case 'description':
          primary = (a.description ?? '').localeCompare(b.description ?? '', 'de');
          break;
        case 'category':
          primary = a.categoryName.localeCompare(b.categoryName, 'de');
          break;
      }
      if (primary !== 0) return primary * direction;
      const tiebreaker =
        a.categoryName.localeCompare(b.categoryName, 'de') || a.name.localeCompare(b.name, 'de');
      return tiebreaker * direction;
    });
  }, [points, searchQuery, categoryFilterId, sortColumn, sortDirection]);

  const hasActiveFilters = searchQuery.trim() !== '' || categoryFilterId !== '';

  const sortableHeader = (label: string, column: SortColumn, align: 'left' | 'right' = 'left') => {
    const active = sortColumn === column;
    return (
      <th className={`px-4 py-3 font-medium ${align === 'right' ? 'text-right' : 'text-left'}`}>
        <button
          type="button"
          onClick={() => toggleSort(column)}
          className={`inline-flex items-center gap-1 rounded-sm transition-colors hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background ${
            active ? 'text-foreground' : 'text-muted-foreground'
          } ${align === 'right' ? 'ml-auto' : ''}`}
          aria-label={`Nach ${label} sortieren`}
        >
          {label}
          {active &&
            (sortDirection === 'asc' ? (
              <ArrowUp className="h-3.5 w-3.5" aria-hidden />
            ) : (
              <ArrowDown className="h-3.5 w-3.5" aria-hidden />
            ))}
        </button>
      </th>
    );
  };

  const categorySelect = (
    value: string,
    onChange: (value: string) => void,
    id?: string
  ) => (
    <select
      id={id}
      className="h-10 w-full rounded-xl border border-input bg-background px-3 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
      value={value}
      onChange={(e) => onChange(e.target.value)}
    >
      <option value="">Kategorie auswählen</option>
      {categories.map((c) => (
        <option key={c.id} value={c.id}>
          {c.name}
        </option>
      ))}
    </select>
  );

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Bewertungspunkte"
          action={
            <Dialog open={createOpen} onOpenChange={setCreateOpen}>
              <DialogTrigger asChild>
                <Button>Neuer Bewertungspunkt</Button>
              </DialogTrigger>
              <DialogContent>
                <DialogHeader>
                  <DialogTitle>Bewertungspunkt erstellen</DialogTitle>
                </DialogHeader>
                <div className="space-y-3">
                  {categorySelect(createCategoryId, setCreateCategoryId)}
                  <Input
                    value={createName}
                    onChange={(e) => setCreateName(e.target.value)}
                    placeholder="Name"
                  />
                  <Input
                    value={createDescription}
                    onChange={(e) => setCreateDescription(e.target.value)}
                    placeholder="Beschreibung (optional)"
                  />
                  <Button
                    disabled={!createCategoryId || !createName.trim() || createMutation.isPending}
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

        {!isLoading && points.length > 0 && (
          <Card>
            <CardContent className="flex flex-wrap items-end gap-4 p-5">
              <div className="relative min-w-[200px] flex-1">
                <Label htmlFor="points-search" className="sr-only">
                  Suche
                </Label>
                <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
                <Input
                  id="points-search"
                  placeholder="Name, Beschreibung oder Kategorie..."
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  className="pl-9"
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="points-category-filter" className="text-xs text-muted-foreground">
                  Kategorie
                </Label>
                <select
                  id="points-category-filter"
                  className={selectClassName}
                  value={categoryFilterId}
                  onChange={(e) => setCategoryFilterId(e.target.value)}
                >
                  <option value="">Alle Kategorien</option>
                  {categories.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              </div>
              {hasActiveFilters && (
                <Button
                  type="button"
                  variant="outline"
                  onClick={() => {
                    setSearchQuery('');
                    setCategoryFilterId('');
                  }}
                >
                  Filter zurücksetzen
                </Button>
              )}
            </CardContent>
          </Card>
        )}

        <Card className="overflow-hidden">
          <CardContent className="p-0 overflow-x-auto">
            <table className="w-full text-sm">
              <thead className="bg-muted/50">
                <tr>
                  {sortableHeader('Kategorie', 'category')}
                  {sortableHeader('Name', 'name')}
                  {sortableHeader('Beschreibung', 'description')}
                  <th className="px-4 py-3 text-right font-medium text-muted-foreground">Aktionen</th>
                </tr>
              </thead>
              <tbody>
                {isLoading ? (
                  <tr>
                    <td className="px-4 py-6 text-muted-foreground" colSpan={4}>
                      Lade Bewertungspunkte...
                    </td>
                  </tr>
                ) : points.length === 0 ? (
                  <tr>
                    <td className="px-4 py-6 text-muted-foreground" colSpan={4}>
                      Keine Bewertungspunkte vorhanden.
                    </td>
                  </tr>
                ) : displayedPoints.length === 0 ? (
                  <tr>
                    <td className="px-4 py-6 text-muted-foreground" colSpan={4}>
                      Keine Bewertungspunkte passen zu den Filtern.
                    </td>
                  </tr>
                ) : (
                  displayedPoints.map((point) => (
                    <tr key={point.id} className="border-t hover:bg-muted/20">
                      <td className="px-4 py-3 text-muted-foreground">{point.categoryName}</td>
                      <td className="px-4 py-3 font-medium">{point.name}</td>
                      <td className="px-4 py-3 text-muted-foreground">{point.description || '—'}</td>
                      <td className="px-4 py-3 text-right space-x-2">
                        <Button
                          size="icon"
                          variant="ghost"
                          className="h-8 w-8"
                          aria-label={`${point.name} bearbeiten`}
                          onClick={() => setEditPoint(point)}
                        >
                          <Pencil className="h-4 w-4" />
                        </Button>
                        <Button
                          size="icon"
                          variant="destructive"
                          className="h-8 w-8 disabled:opacity-40"
                          aria-label={`${point.name} löschen`}
                          disabled={point.internshipCount > 0}
                          title={
                            point.internshipCount > 0
                              ? 'Bewertungspunkt mit Praktika-Zuordnung kann nicht gelöscht werden'
                              : undefined
                          }
                          onClick={() => {
                            setDeleteError(null);
                            setDeletePoint(point);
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

        <Dialog open={!!editPoint} onOpenChange={(open) => !open && setEditPoint(null)}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Bewertungspunkt bearbeiten</DialogTitle>
            </DialogHeader>
            <div className="space-y-3">
              <div>
                <Label htmlFor="edit-point-category">Kategorie</Label>
                {categorySelect(editCategoryId, setEditCategoryId, 'edit-point-category')}
              </div>
              <div>
                <Label htmlFor="edit-point-name">Name</Label>
                <Input
                  id="edit-point-name"
                  value={editName}
                  onChange={(e) => setEditName(e.target.value)}
                  placeholder="Name"
                />
              </div>
              <div>
                <Label htmlFor="edit-point-description">Beschreibung</Label>
                <Input
                  id="edit-point-description"
                  value={editDescription}
                  onChange={(e) => setEditDescription(e.target.value)}
                  placeholder="Beschreibung (optional)"
                />
              </div>
            </div>
            <DialogFooter>
              <Button variant="outline" onClick={() => setEditPoint(null)}>
                Abbrechen
              </Button>
              <Button
                disabled={!editCategoryId || !editName.trim() || updateMutation.isPending}
                onClick={() => updateMutation.mutate()}
              >
                {updateMutation.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
                Speichern
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>

        <Dialog open={!!deletePoint} onOpenChange={closeDeleteDialog}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Bewertungspunkt löschen</DialogTitle>
              <DialogDescription>
                {deletePoint && deletePoint.internshipCount > 0 ? (
                  <>
                    Der Bewertungspunkt &quot;{deletePoint.name}&quot; ist {deletePoint.internshipCount}{' '}
                    Praktikum
                    {deletePoint.internshipCount === 1 ? '' : 'en'} zugeordnet und kann deshalb nicht
                    gelöscht werden. Entfernen Sie zuerst alle Zuordnungen in den betroffenen Praktika.
                  </>
                ) : deletePoint ? (
                  <>
                    Soll der Bewertungspunkt &quot;{deletePoint.name}&quot; wirklich gelöscht werden?
                    Diese Aktion kann nicht rückgängig gemacht werden.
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
                {deletePoint && deletePoint.internshipCount > 0 ? 'Schließen' : 'Abbrechen'}
              </Button>
              {deletePoint && deletePoint.internshipCount === 0 && (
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
