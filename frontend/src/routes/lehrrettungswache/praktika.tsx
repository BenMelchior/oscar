import { useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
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
  createInternship,
  deleteInternship,
  exportLehrrettungswacheCatalog,
  fetchInternships,
  importLehrrettungswacheCatalog,
  type CatalogExport,
  type CatalogImportResult,
  type InternshipListItem,
} from '@/lib/admin-api';
import {
  canDisableInternshipCaptureTracking,
  INTERNSHIP_CAPTURE_TRACKING_ERROR,
  isInternshipCaptureTrackingValid,
} from '@/lib/internship-capture';
import { fetchMe } from '@/lib/auth';
import { Download, Loader2, Pencil, Trash2, Upload } from 'lucide-react';

export function PraktikaPage() {
  const queryClient = useQueryClient();
  const [createOpen, setCreateOpen] = useState(false);
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [standbyHours, setStandbyHours] = useState('');
  const [standbyHoursExtension, setStandbyHoursExtension] = useState('');
  const [trackStandbyHours, setTrackStandbyHours] = useState(true);
  const [trackIncidents, setTrackIncidents] = useState(false);
  const [incidents, setIncidents] = useState('');
  const [incidentsExtension, setIncidentsExtension] = useState('');
  const [deleteInternshipTarget, setDeleteInternshipTarget] = useState<InternshipListItem | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);

  const parseOptionalNumber = (value: string): number | null => {
    const trimmed = value.trim();
    if (!trimmed) return null;
    const parsed = Number(trimmed);
    return Number.isFinite(parsed) ? parsed : null;
  };

  const fileInputRef = useRef<HTMLInputElement>(null);
  const [exporting, setExporting] = useState(false);
  const [actionMessage, setActionMessage] = useState<{
    kind: 'success' | 'error';
    text: string;
  } | null>(null);

  const { data: me } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
  });
  const canExport = me?.permissions?.includes('lehrrettungswache:export') ?? false;
  const canImport = me?.permissions?.includes('lehrrettungswache:import') ?? false;

  const { data: internships = [], isLoading } = useQuery({
    queryKey: ['lehrrettungswache', 'internships'],
    queryFn: fetchInternships,
  });

  const handleExport = async () => {
    setActionMessage(null);
    setExporting(true);
    try {
      const data = await exportLehrrettungswacheCatalog();
      const blob = new Blob([JSON.stringify(data, null, 2)], {
        type: 'application/json',
      });
      const url = URL.createObjectURL(blob);
      const stamp = new Date().toISOString().slice(0, 10);
      const link = document.createElement('a');
      link.href = url;
      link.download = `lehrrettungswache-katalog-${stamp}.json`;
      document.body.appendChild(link);
      link.click();
      link.remove();
      URL.revokeObjectURL(url);
    } catch (err) {
      setActionMessage({
        kind: 'error',
        text: err instanceof Error ? err.message : 'Export fehlgeschlagen.',
      });
    } finally {
      setExporting(false);
    }
  };

  const importMutation = useMutation({
    mutationFn: (data: CatalogExport) => importLehrrettungswacheCatalog(data),
    onSuccess: (result: CatalogImportResult) => {
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache'] });
      setActionMessage({
        kind: 'success',
        text: `Import erfolgreich: ${result.categoriesCreated} Kategorien, ${result.evaluationPointsCreated} Bewertungspunkte, ${result.internshipsCreated} neue / ${result.internshipsUpdated} aktualisierte Praktika, ${result.assignmentsUpserted} Zuordnungen.`,
      });
    },
    onError: (err) => {
      setActionMessage({
        kind: 'error',
        text: err instanceof Error ? err.message : 'Import fehlgeschlagen.',
      });
    },
  });

  const MAX_CATALOG_IMPORT_BYTES = 2 * 1024 * 1024;

  const handleImportFile = async (file: File) => {
    setActionMessage(null);
    if (file.size > MAX_CATALOG_IMPORT_BYTES) {
      setActionMessage({
        kind: 'error',
        text: 'Datei zu groß (max. 2 MB).',
      });
      return;
    }
    let parsed: CatalogExport;
    try {
      parsed = JSON.parse(await file.text()) as CatalogExport;
    } catch {
      setActionMessage({ kind: 'error', text: 'Ungültige JSON-Datei.' });
      return;
    }
    importMutation.mutate(parsed);
  };

  const createMutation = useMutation({
    mutationFn: () => {
      if (!isInternshipCaptureTrackingValid(trackStandbyHours, trackIncidents)) {
        throw new Error(INTERNSHIP_CAPTURE_TRACKING_ERROR);
      }
      return createInternship({
        name,
        description,
        trackStandbyHours,
        trackIncidents,
        standbyHours: trackStandbyHours ? parseOptionalNumber(standbyHours) : null,
        standbyHoursExtension: trackStandbyHours ? parseOptionalNumber(standbyHoursExtension) : null,
        incidents: trackIncidents ? parseOptionalNumber(incidents) : null,
        incidentsExtension: trackIncidents ? parseOptionalNumber(incidentsExtension) : null,
      });
    },
    onSuccess: () => {
      setName('');
      setDescription('');
      setTrackStandbyHours(true);
      setTrackIncidents(false);
      setStandbyHours('');
      setStandbyHoursExtension('');
      setIncidents('');
      setIncidentsExtension('');
      setCreateOpen(false);
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'internships'] });
    },
  });
  const deleteMutation = useMutation({
    mutationFn: () => {
      if (!deleteInternshipTarget) throw new Error('Kein Praktikum ausgewählt');
      if (deleteInternshipTarget.activeMemberInternshipCount > 0) {
        throw new Error('Praktikum mit aktiven Praktikanten kann nicht gelöscht werden.');
      }
      return deleteInternship(deleteInternshipTarget.id);
    },
    onSuccess: () => {
      setDeleteInternshipTarget(null);
      setDeleteError(null);
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'internships'] });
    },
    onError: (err: Error) => {
      setDeleteError(err.message);
    },
  });

  const captureTrackingValid = isInternshipCaptureTrackingValid(
    trackStandbyHours,
    trackIncidents
  );

  const closeDeleteDialog = (open: boolean) => {
    if (!open) {
      setDeleteInternshipTarget(null);
      setDeleteError(null);
    }
  };

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Praktika"
          action={
            <div className="flex flex-wrap items-center gap-2">
              {canImport && (
                <input
                  ref={fileInputRef}
                  type="file"
                  accept="application/json,.json"
                  className="hidden"
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    if (file) void handleImportFile(file);
                    e.target.value = '';
                  }}
                />
              )}
              {canExport && (
                <Button variant="outline" onClick={() => void handleExport()} disabled={exporting}>
                  {exporting ? (
                    <Loader2 className="h-4 w-4 animate-spin" />
                  ) : (
                    <Download className="h-4 w-4" />
                  )}
                  Exportieren
                </Button>
              )}
              {canImport && (
                <Button
                  variant="outline"
                  onClick={() => fileInputRef.current?.click()}
                  disabled={importMutation.isPending}
                >
                  {importMutation.isPending ? (
                    <Loader2 className="h-4 w-4 animate-spin" />
                  ) : (
                    <Upload className="h-4 w-4" />
                  )}
                  Importieren
                </Button>
              )}
            <Dialog open={createOpen} onOpenChange={setCreateOpen}>
              <DialogTrigger asChild>
                <Button>Neues Praktikum</Button>
              </DialogTrigger>
              <DialogContent>
                <DialogHeader>
                  <DialogTitle>Praktikum erstellen</DialogTitle>
                </DialogHeader>
                <div className="space-y-4">
                  <div>
                    <Label htmlFor="new-internship-name">Name</Label>
                    <Input
                      id="new-internship-name"
                      value={name}
                      onChange={(e) => setName(e.target.value)}
                      placeholder="Name"
                    />
                  </div>
                  <div>
                    <Label htmlFor="new-internship-description">Beschreibung</Label>
                    <Input
                      id="new-internship-description"
                      value={description}
                      onChange={(e) => setDescription(e.target.value)}
                      placeholder="Beschreibung (optional)"
                    />
                  </div>
                  <div className="space-y-3 rounded-xl border border-border/70 bg-muted/20 px-4 py-3">
                    <div className="flex items-center justify-between gap-3">
                      <Label htmlFor="new-track-standby-hours" className="text-sm font-medium">
                        Bereitschaftsstunden erfassen
                      </Label>
                      <Switch
                        id="new-track-standby-hours"
                        checked={trackStandbyHours}
                        onCheckedChange={(checked) => {
                          if (
                            !checked &&
                            !canDisableInternshipCaptureTracking(
                              trackStandbyHours,
                              trackIncidents,
                              'standby'
                            )
                          ) {
                            return;
                          }
                          setTrackStandbyHours(checked);
                        }}
                      />
                    </div>
                    {trackStandbyHours && (
                      <>
                        <div>
                          <Label htmlFor="new-standby-hours">Bereitschaftsstunden</Label>
                          <Input
                            id="new-standby-hours"
                            type="number"
                            min={0}
                            className="mt-1.5"
                            value={standbyHours}
                            onChange={(e) => setStandbyHours(e.target.value)}
                            placeholder="z. B. 120"
                          />
                        </div>
                        <div>
                          <Label htmlFor="new-standby-hours-extension">
                            Verlängerung (Bereitschaftsstunden)
                          </Label>
                          <Input
                            id="new-standby-hours-extension"
                            type="number"
                            min={0}
                            className="mt-1.5"
                            value={standbyHoursExtension}
                            onChange={(e) => setStandbyHoursExtension(e.target.value)}
                            placeholder="z. B. 24"
                          />
                        </div>
                      </>
                    )}
                  </div>
                  <div className="space-y-3 rounded-xl border border-border/70 bg-muted/20 px-4 py-3">
                    <div className="flex items-center justify-between gap-3">
                      <Label htmlFor="new-track-incidents" className="text-sm font-medium">
                        Einsätze erfassen
                      </Label>
                      <Switch
                        id="new-track-incidents"
                        checked={trackIncidents}
                        onCheckedChange={(checked) => {
                          if (
                            !checked &&
                            !canDisableInternshipCaptureTracking(
                              trackStandbyHours,
                              trackIncidents,
                              'incidents'
                            )
                          ) {
                            return;
                          }
                          setTrackIncidents(checked);
                        }}
                      />
                    </div>
                    {trackIncidents && (
                      <>
                        <div>
                          <Label htmlFor="new-incidents">Einsätze gesamt</Label>
                          <Input
                            id="new-incidents"
                            type="number"
                            min={0}
                            className="mt-1.5"
                            value={incidents}
                            onChange={(e) => setIncidents(e.target.value)}
                            placeholder="z. B. 20"
                          />
                        </div>
                        <div>
                          <Label htmlFor="new-incidents-extension">Verlängerung (Einsätze)</Label>
                          <Input
                            id="new-incidents-extension"
                            type="number"
                            min={0}
                            className="mt-1.5"
                            value={incidentsExtension}
                            onChange={(e) => setIncidentsExtension(e.target.value)}
                            placeholder="z. B. 5"
                          />
                        </div>
                      </>
                    )}
                  </div>
                  {!captureTrackingValid && (
                    <p className="text-sm text-destructive" role="alert">
                      {INTERNSHIP_CAPTURE_TRACKING_ERROR}
                    </p>
                  )}
                  {createMutation.isError && (
                    <p className="text-sm text-destructive" role="alert">
                      {(createMutation.error as Error).message}
                    </p>
                  )}
                  <Button
                    disabled={
                      createMutation.isPending || !name.trim() || !captureTrackingValid
                    }
                    onClick={() => createMutation.mutate()}
                  >
                    Speichern
                  </Button>
                </div>
              </DialogContent>
            </Dialog>
            </div>
          }
        />

        {actionMessage && (
          <div
            className={
              actionMessage.kind === 'success'
                ? 'rounded-lg border border-emerald-500/40 bg-emerald-500/10 px-4 py-3 text-sm text-emerald-700 dark:text-emerald-300'
                : 'rounded-lg border border-destructive/40 bg-destructive/10 px-4 py-3 text-sm text-destructive'
            }
          >
            {actionMessage.text}
          </div>
        )}

        <Card className="overflow-hidden">
          <CardContent className="p-0 overflow-x-auto">
            <table className="w-full text-sm">
              <thead className="bg-muted/50">
                <tr>
                  <th className="text-left px-4 py-3 font-medium">Name</th>
                  <th className="text-left px-4 py-3 font-medium">Beschreibung</th>
                  <th className="text-right px-4 py-3 font-medium">Aktionen</th>
                </tr>
              </thead>
              <tbody>
                {isLoading ? (
                  <tr><td className="px-4 py-6 text-muted-foreground" colSpan={3}>Lade Praktika...</td></tr>
                ) : internships.length === 0 ? (
                  <tr><td className="px-4 py-6 text-muted-foreground" colSpan={3}>Keine Praktika vorhanden.</td></tr>
                ) : (
                  internships.map((internship) => {
                    return (
                      <tr key={internship.id} className="border-t hover:bg-muted/20">
                        <td className="px-4 py-3 font-medium">
                          <Link
                            to="/training/internships/$internshipId"
                            params={{ internshipId: internship.id }}
                            className="inline-flex items-center rounded-sm hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                          >
                            {internship.name}
                          </Link>
                        </td>
                        <td className="px-4 py-3 text-muted-foreground">{internship.description || '—'}</td>
                        <td className="px-4 py-3 text-right">
                          <div className="inline-flex flex-wrap justify-end gap-2">
                          <Link
                            to="/training/internships/$internshipId"
                            params={{ internshipId: internship.id }}
                          >
                            <Button size="icon" variant="ghost" className="h-8 w-8" aria-label={`${internship.name} bearbeiten`}>
                              <Pencil className="h-4 w-4" />
                            </Button>
                          </Link>
                          <Button
                            size="icon"
                            variant="destructive"
                            className="h-8 w-8 disabled:opacity-40"
                            aria-label={`${internship.name} löschen`}
                            disabled={internship.activeMemberInternshipCount > 0}
                            title={
                              internship.activeMemberInternshipCount > 0
                                ? 'Praktikum mit aktiven Praktikanten kann nicht gelöscht werden'
                                : undefined
                            }
                            onClick={() => {
                              setDeleteError(null);
                              setDeleteInternshipTarget(internship);
                            }}
                          >
                            <Trash2 className="h-4 w-4" />
                          </Button>
                          </div>
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </CardContent>
        </Card>

        <Dialog open={!!deleteInternshipTarget} onOpenChange={closeDeleteDialog}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Praktikum löschen</DialogTitle>
              <DialogDescription>
                {deleteInternshipTarget && deleteInternshipTarget.activeMemberInternshipCount > 0 ? (
                  <>
                    Das Praktikum &quot;{deleteInternshipTarget.name}&quot; hat noch{' '}
                    {deleteInternshipTarget.activeMemberInternshipCount === 1
                      ? 'einen aktiven Praktikanten'
                      : `${deleteInternshipTarget.activeMemberInternshipCount} aktive Praktikanten`}{' '}
                    und kann deshalb nicht gelöscht werden. Beenden oder ändern Sie zuerst die
                    betroffenen Einträge unter Praktikanten.
                  </>
                ) : deleteInternshipTarget ? (
                  <>
                    Soll das Praktikum &quot;{deleteInternshipTarget.name}&quot; wirklich gelöscht werden?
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
                {deleteInternshipTarget && deleteInternshipTarget.activeMemberInternshipCount > 0
                  ? 'Schließen'
                  : 'Abbrechen'}
              </Button>
              {deleteInternshipTarget &&
                deleteInternshipTarget.activeMemberInternshipCount === 0 && (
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
