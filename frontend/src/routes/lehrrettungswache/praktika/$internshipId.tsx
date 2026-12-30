import { useEffect, useMemo, useState } from 'react';
import { Link, useNavigate, useParams } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog';
import {
  assignInternshipEvaluationPoint,
  fetchEvaluationPoints,
  fetchInternshipEvaluationPoints,
  fetchInternships,
  removeInternshipEvaluationPoint,
  updateInternship,
  updateInternshipEvaluationPoint,
  type EvaluationPointListItem,
  type InternshipEvaluationPointItem,
  type InternshipListItem,
} from '@/lib/admin-api';
import {
  canDisableInternshipCaptureTracking,
  INTERNSHIP_CAPTURE_TRACKING_ERROR,
  isInternshipCaptureTrackingValid,
} from '@/lib/internship-capture';
import { Plus, Trash2 } from 'lucide-react';

type PointEdit = {
  isRequired: boolean;
  requiredCount: string;
};

function pointEditDiffers(point: { isRequired: boolean; requiredEvaluationCount: number | null }, edit: PointEdit): boolean {
  const editCount = edit.isRequired ? Math.max(1, Number.parseInt(edit.requiredCount, 10) || 1) : null;
  const serverCount = point.isRequired ? (point.requiredEvaluationCount ?? 1) : null;
  return edit.isRequired !== point.isRequired || editCount !== serverCount;
}

const EMPTY_INTERNSHIPS: InternshipListItem[] = [];
const EMPTY_EVALUATION_POINTS: EvaluationPointListItem[] = [];
const EMPTY_ASSIGNED_POINTS: InternshipEvaluationPointItem[] = [];

function buildInternshipFormKey(internship: InternshipListItem): string {
  return [
    internship.id,
    internship.name,
    internship.description ?? '',
    internship.trackStandbyHours,
    internship.trackIncidents,
    internship.standbyHours ?? '',
    internship.standbyHoursExtension ?? '',
    internship.incidents ?? '',
    internship.incidentsExtension ?? '',
  ].join('|');
}

function buildAssignedPointsKey(points: InternshipEvaluationPointItem[]): string {
  return points
    .map(
      (point) =>
        `${point.evaluationPointId}:${point.isRequired}:${point.requiredEvaluationCount ?? ''}`
    )
    .sort()
    .join('|');
}

function buildPointEditsFromAssigned(
  points: InternshipEvaluationPointItem[]
): Record<string, PointEdit> {
  return Object.fromEntries(
    points.map((point) => [
      point.evaluationPointId,
      {
        isRequired: point.isRequired,
        requiredCount: String(point.requiredEvaluationCount ?? 1),
      },
    ])
  );
}

export function PraktikumDetailPage() {
  const { internshipId } = useParams({ strict: false }) as { internshipId: string };
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const { data: internshipsData } = useQuery({
    queryKey: ['lehrrettungswache', 'internships'],
    queryFn: fetchInternships,
  });
  const internships = internshipsData ?? EMPTY_INTERNSHIPS;
  const internship = internships.find((i) => i.id === internshipId);

  const [name, setName] = useState(internship?.name ?? '');
  const [description, setDescription] = useState(internship?.description ?? '');
  const [trackStandbyHours, setTrackStandbyHours] = useState(internship?.trackStandbyHours ?? true);
  const [trackIncidents, setTrackIncidents] = useState(internship?.trackIncidents ?? false);
  const [standbyHours, setStandbyHours] = useState<string>(internship?.standbyHours?.toString() ?? '');
  const [standbyHoursExtension, setStandbyHoursExtension] = useState<string>(internship?.standbyHoursExtension?.toString() ?? '');
  const [incidents, setIncidents] = useState<string>(internship?.incidents?.toString() ?? '');
  const [incidentsExtension, setIncidentsExtension] = useState<string>(internship?.incidentsExtension?.toString() ?? '');
  const [pointIdToAssign, setPointIdToAssign] = useState('');
  const [assignRequired, setAssignRequired] = useState(false);
  const [assignRequiredCount, setAssignRequiredCount] = useState('1');
  const [addPointOpen, setAddPointOpen] = useState(false);
  const [pointEdits, setPointEdits] = useState<Record<string, PointEdit>>({});

  const { data: pointsData } = useQuery({
    queryKey: ['lehrrettungswache', 'evaluationPoints'],
    queryFn: fetchEvaluationPoints,
  });
  const { data: assignedPointsData } = useQuery({
    queryKey: ['lehrrettungswache', 'internshipPoints', internshipId],
    queryFn: () => fetchInternshipEvaluationPoints(internshipId),
  });
  const points = pointsData ?? EMPTY_EVALUATION_POINTS;
  const assignedPoints = assignedPointsData ?? EMPTY_ASSIGNED_POINTS;

  const internshipFormKey = internship ? buildInternshipFormKey(internship) : '';
  const assignedPointsKey = useMemo(
    () => buildAssignedPointsKey(assignedPoints),
    [assignedPoints]
  );

  const assignedPointIds = useMemo(
    () => new Set(assignedPoints.map((p) => p.evaluationPointId)),
    [assignedPoints]
  );
  const unassignedPoints = points.filter((p) => !assignedPointIds.has(p.id));
  const unassignedPointsByCategory = useMemo(() => {
    const groups = new Map<string, typeof points>();
    for (const point of points) {
      if (assignedPointIds.has(point.id)) continue;
      const key = point.categoryName || 'Ohne Kategorie';
      const current = groups.get(key) ?? [];
      current.push(point);
      groups.set(key, current);
    }
    return Array.from(groups.entries())
      .sort(([a], [b]) => a.localeCompare(b, 'de'))
      .map(
        ([category, items]) =>
          [category, [...items].sort((a, b) => a.name.localeCompare(b.name, 'de'))] as const
      );
  }, [points, assignedPointIds]);
  const assignedPointsByCategory = useMemo(() => {
    const groups = new Map<string, typeof assignedPoints>();
    for (const point of assignedPoints) {
      const key = point.categoryName || 'Ohne Kategorie';
      const current = groups.get(key) ?? [];
      current.push(point);
      groups.set(key, current);
    }
    return Array.from(groups.entries()).sort(([a], [b]) => a.localeCompare(b, 'de'));
  }, [assignedPoints]);

  useEffect(() => {
    if (!internship) return;
    setName(internship.name);
    setDescription(internship.description ?? '');
    setTrackStandbyHours(internship.trackStandbyHours ?? true);
    setTrackIncidents(internship.trackIncidents ?? false);
    setStandbyHours(internship.standbyHours?.toString() ?? '');
    setStandbyHoursExtension(internship.standbyHoursExtension?.toString() ?? '');
    setIncidents(internship.incidents?.toString() ?? '');
    setIncidentsExtension(internship.incidentsExtension?.toString() ?? '');
  }, [internshipFormKey]);

  useEffect(() => {
    const nextEdits = buildPointEditsFromAssigned(assignedPoints);
    setPointEdits((prev) => {
      const prevKeys = Object.keys(prev).sort();
      const nextKeys = Object.keys(nextEdits).sort();
      if (
        prevKeys.length === nextKeys.length &&
        prevKeys.every((key, index) => key === nextKeys[index]) &&
        prevKeys.every(
          (key) =>
            prev[key]?.isRequired === nextEdits[key]?.isRequired &&
            prev[key]?.requiredCount === nextEdits[key]?.requiredCount
        )
      ) {
        return prev;
      }
      return nextEdits;
    });
  }, [assignedPointsKey]);

  const parseOptionalNumber = (value: string): number | null => {
    const trimmed = value.trim();
    if (!trimmed) return null;
    const parsed = Number(trimmed);
    return Number.isFinite(parsed) ? parsed : null;
  };

  const parseRequiredCount = (value: string): number =>
    Math.max(1, Number.parseInt(value, 10) || 1);

  const captureTrackingValid = isInternshipCaptureTrackingValid(
    trackStandbyHours,
    trackIncidents
  );

  const updateMutation = useMutation({
    mutationFn: async () => {
      if (!captureTrackingValid) {
        throw new Error(INTERNSHIP_CAPTURE_TRACKING_ERROR);
      }
      await updateInternship(internshipId, {
        name,
        description,
        trackStandbyHours,
        trackIncidents,
        standbyHours: trackStandbyHours ? parseOptionalNumber(standbyHours) : null,
        standbyHoursExtension: trackStandbyHours ? parseOptionalNumber(standbyHoursExtension) : null,
        incidents: trackIncidents ? parseOptionalNumber(incidents) : null,
        incidentsExtension: trackIncidents ? parseOptionalNumber(incidentsExtension) : null,
      });

      const pointUpdates = assignedPoints
        .map((p) => {
          const edit = pointEdits[p.evaluationPointId];
          if (!edit || !pointEditDiffers(p, edit)) return null;
          return updateInternshipEvaluationPoint(internshipId, p.evaluationPointId, {
            isRequired: edit.isRequired,
            requiredEvaluationCount: edit.isRequired
              ? parseRequiredCount(edit.requiredCount)
              : null,
          });
        })
        .filter((update): update is Promise<void> => update !== null);

      await Promise.all(pointUpdates);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'internships'] });
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'internshipPoints', internshipId] });
      navigate({ to: '/training/internships' });
    },
  });

  const assignMutation = useMutation({
    mutationFn: () =>
      assignInternshipEvaluationPoint(internshipId, {
        evaluationPointId: pointIdToAssign,
        isRequired: assignRequired,
        requiredEvaluationCount: assignRequired ? parseRequiredCount(assignRequiredCount) : null,
      }),
    onSuccess: () => {
      setPointIdToAssign('');
      setAssignRequired(false);
      setAssignRequiredCount('1');
      setAddPointOpen(false);
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'internshipPoints', internshipId] });
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'evaluationPoints'] });
    },
  });
  const removeAssignmentMutation = useMutation({
    mutationFn: (pointId: string) => removeInternshipEvaluationPoint(internshipId, pointId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'internshipPoints', internshipId] });
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'evaluationPoints'] });
    },
  });

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader title="Praktikum bearbeiten" />

        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (!name.trim()) return;
            updateMutation.mutate();
          }}
        >
          <div className="grid gap-8 lg:grid-cols-12">
            <div className="space-y-4 lg:col-span-8">
              <Card>
                <CardContent className="space-y-4 p-6">
                  <h2 className="font-medium">Details</h2>
                  <div>
                    <Label htmlFor="internship-name">Name</Label>
                    <Input
                      id="internship-name"
                      value={name}
                      onChange={(e) => setName(e.target.value)}
                      placeholder="Name"
                    />
                  </div>
                  <div>
                    <Label htmlFor="internship-description">Beschreibung</Label>
                    <Input
                      id="internship-description"
                      value={description}
                      onChange={(e) => setDescription(e.target.value)}
                      placeholder="Beschreibung (optional)"
                    />
                  </div>
                  <div className="space-y-3 rounded-xl border border-border/70 bg-muted/20 px-4 py-3">
                    <div className="flex items-center justify-between gap-3">
                      <Label htmlFor="track-standby-hours" className="text-sm font-medium">
                        Bereitschaftsstunden erfassen
                      </Label>
                      <Switch
                        id="track-standby-hours"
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
                          <Label htmlFor="standby-hours">Bereitschaftsstunden</Label>
                          <Input
                            id="standby-hours"
                            type="number"
                            min={0}
                            className="mt-1.5"
                            value={standbyHours}
                            onChange={(e) => setStandbyHours(e.target.value)}
                            placeholder="z. B. 120"
                          />
                        </div>
                        <div>
                          <Label htmlFor="standby-hours-extension">
                            Verlängerung (Bereitschaftsstunden)
                          </Label>
                          <Input
                            id="standby-hours-extension"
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
                      <Label htmlFor="track-incidents" className="text-sm font-medium">
                        Einsätze erfassen
                      </Label>
                      <Switch
                        id="track-incidents"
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
                          <Label htmlFor="incidents">Einsätze gesamt</Label>
                          <Input
                            id="incidents"
                            type="number"
                            min={0}
                            className="mt-1.5"
                            value={incidents}
                            onChange={(e) => setIncidents(e.target.value)}
                            placeholder="z. B. 20"
                          />
                        </div>
                        <div>
                          <Label htmlFor="incidents-extension">Verlängerung (Einsätze)</Label>
                          <Input
                            id="incidents-extension"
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
                </CardContent>
              </Card>
            </div>

            <div className="space-y-6 lg:col-span-4">
              <Card>
                <CardContent className="space-y-3 p-6">
                  <h2 className="font-medium">Aktionen</h2>
                  {updateMutation.isError && (
                    <p className="text-sm text-destructive" role="alert">
                      {(updateMutation.error as Error).message}
                    </p>
                  )}
                  <Button
                    type="submit"
                    className="w-full"
                    disabled={!name.trim() || !captureTrackingValid || updateMutation.isPending}
                  >
                    Speichern
                  </Button>
                  <Link to="/training/internships" className="block">
                    <Button type="button" variant="outline" className="w-full">
                      Abbrechen
                    </Button>
                  </Link>
                </CardContent>
              </Card>
            </div>
          </div>
          <div className="grid gap-8 lg:grid-cols-12">
            <div className="lg:col-span-8">
              <Card>
                <CardContent className="space-y-4 p-6">
                  <div className="flex items-center justify-between">
              <h2 className="font-medium">Zugeordnete Bewertungspunkte</h2>
              <Dialog open={addPointOpen} onOpenChange={setAddPointOpen}>
                <DialogTrigger asChild>
                  <Button
                    size="icon"
                    aria-label="Bewertungspunkt hinzufügen"
                    disabled={unassignedPoints.length === 0}
                  >
                    <Plus className="h-4 w-4" />
                  </Button>
                </DialogTrigger>
                <DialogContent>
                  <DialogHeader>
                    <DialogTitle>Bewertungspunkt hinzufügen</DialogTitle>
                  </DialogHeader>
                  <div className="space-y-4">
                    <div>
                      <Label htmlFor="assign-point">Bewertungspunkt</Label>
                      <select
                        id="assign-point"
                        className="mt-1.5 h-10 w-full rounded-xl border border-input bg-background px-3 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                        value={pointIdToAssign}
                        onChange={(e) => setPointIdToAssign(e.target.value)}
                      >
                        <option value="">Bewertungspunkt auswählen</option>
                        {unassignedPointsByCategory.map(([category, items]) => (
                          <optgroup key={category} label={category}>
                            {items.map((p) => (
                              <option key={p.id} value={p.id}>
                                {'\u00A0\u00A0'}{p.name}
                              </option>
                            ))}
                          </optgroup>
                        ))}
                      </select>
                    </div>
                    <div className="rounded-xl border border-border/70 bg-muted/20 px-4 py-3">
                      <Label htmlFor="assign-required" className="mb-2 block text-sm font-medium">
                        Notwendig
                      </Label>
                      <div className="flex justify-end">
                        <Switch
                          id="assign-required"
                          checked={assignRequired}
                          onCheckedChange={setAssignRequired}
                        />
                      </div>
                    </div>
                    {assignRequired && (
                      <div>
                        <Label htmlFor="assign-required-count">Anzahl Bewertungen</Label>
                        <Input
                          id="assign-required-count"
                          type="number"
                          min={1}
                          className="mt-1.5"
                          value={assignRequiredCount}
                          onChange={(e) => setAssignRequiredCount(e.target.value)}
                        />
                      </div>
                    )}
                    <Button
                      className="w-full"
                      disabled={!pointIdToAssign || assignMutation.isPending}
                      onClick={() => assignMutation.mutate()}
                    >
                      Hinzufügen
                    </Button>
                  </div>
                </DialogContent>
              </Dialog>
            </div>

            {assignedPointsByCategory.length === 0 ? (
              <p className="text-sm text-muted-foreground">Noch keine Bewertungspunkte zugewiesen.</p>
            ) : (
              <>
                <div className="grid grid-cols-[1fr_100px_120px_48px] items-center gap-2 px-2 text-xs font-medium text-muted-foreground">
                  <span>Bewertungspunkt</span>
                  <span className="text-center">Notwendig</span>
                  <span className="text-center">Anzahl</span>
                  <span />
                </div>
                {assignedPointsByCategory.map(([category, items]) => (
                <div key={category} className="space-y-2">
                  <h3 className="text-sm font-medium text-muted-foreground">{category}</h3>
                  {items.map((p) => {
                    const edit = pointEdits[p.evaluationPointId] ?? {
                      isRequired: p.isRequired,
                      requiredCount: String(p.requiredEvaluationCount ?? 1),
                    };
                    return (
                    <div key={p.evaluationPointId} className="grid grid-cols-[1fr_100px_120px_48px] items-center gap-2 rounded border p-2">
                      <div>
                        <div className="font-medium">{p.pointName}</div>
                        <div className="text-xs text-muted-foreground">{p.pointDescription || '—'}</div>
                      </div>
                      <div className="flex justify-center">
                        <Switch
                          id={`required-${p.evaluationPointId}`}
                          checked={edit.isRequired}
                          onCheckedChange={(checked) =>
                            setPointEdits((prev) => ({
                              ...prev,
                              [p.evaluationPointId]: {
                                isRequired: checked,
                                requiredCount: checked
                                  ? (prev[p.evaluationPointId]?.requiredCount ??
                                    String(p.requiredEvaluationCount ?? 1))
                                  : (prev[p.evaluationPointId]?.requiredCount ?? '1'),
                              },
                            }))
                          }
                        />
                      </div>
                      <div className="flex justify-center">
                        {edit.isRequired && (
                          <Input
                            type="number"
                            min={1}
                            className="h-8 w-20 text-center"
                            value={edit.requiredCount}
                            disabled={updateMutation.isPending}
                            onChange={(e) =>
                              setPointEdits((prev) => ({
                                ...prev,
                                [p.evaluationPointId]: {
                                  ...edit,
                                  requiredCount: e.target.value,
                                },
                              }))
                            }
                          />
                        )}
                      </div>
                      <div className="flex justify-center">
                        <Button
                          type="button"
                          size="icon"
                          variant="destructive"
                          className="h-8 w-8"
                          aria-label={`${p.pointName} entfernen`}
                          onClick={() => removeAssignmentMutation.mutate(p.evaluationPointId)}
                        >
                          <Trash2 className="h-4 w-4" />
                        </Button>
                      </div>
                    </div>
                    );
                  })}
                </div>
              ))}
              </>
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
