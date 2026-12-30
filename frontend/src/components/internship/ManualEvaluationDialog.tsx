import { useEffect, useMemo, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import {
  createManualTrainingEvaluation,
  fetchManualEvaluationMemberInternships,
  fetchManualEvaluationTemplatePoints,
  type ManualEvaluationMemberInternshipItem,
} from '@/lib/api';
import { cn } from '@/lib/utils';
import { Loader2, Star } from 'lucide-react';

function StarRatingInput({
  value,
  onChange,
}: {
  value: number;
  onChange: (stars: number) => void;
}) {
  const [hover, setHover] = useState(0);
  const display = hover || value;

  return (
    <div className="flex gap-1" onMouseLeave={() => setHover(0)}>
      {[1, 2, 3, 4, 5].map((n) => (
        <button
          key={n}
          type="button"
          onMouseEnter={() => setHover(n)}
          onClick={() => onChange(n)}
          className="rounded p-0.5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          aria-label={`${n} Sterne`}
        >
          <Star
            className={cn(
              'h-5 w-5',
              n <= display ? 'fill-amber-400 text-amber-400' : 'text-muted-foreground/30'
            )}
          />
        </button>
      ))}
    </div>
  );
}

export function ManualEvaluationDialog({
  open,
  onOpenChange,
  returnTo,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  returnTo?: {
    search?: {
      internshipId?: string;
      preceptorId?: string;
      status?: string;
    };
  };
}) {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [memberQuery, setMemberQuery] = useState('');
  const [selectedUserId, setSelectedUserId] = useState('');
  const [memberInternshipId, setMemberInternshipId] = useState('');
  const [selectedPointIds, setSelectedPointIds] = useState<Set<string>>(new Set());
  const [starsByPoint, setStarsByPoint] = useState<Record<string, number>>({});
  const [commentByPoint, setCommentByPoint] = useState<Record<string, string>>({});

  const { data: activeMemberInternships = [] } = useQuery({
    queryKey: ['internship-requests', 'manual-evaluation', 'member-internships'],
    queryFn: () => fetchManualEvaluationMemberInternships(),
    enabled: open,
  });

  const memberOptions = useMemo(() => {
    const map = new Map<string, { userId: string; displayName: string; handle: string }>();
    for (const item of activeMemberInternships) {
      if (!map.has(item.userId)) {
        map.set(item.userId, {
          userId: item.userId,
          displayName: item.userDisplayName,
          handle: item.userHandle,
        });
      }
    }
    return [...map.values()].sort((a, b) => a.displayName.localeCompare(b.displayName));
  }, [activeMemberInternships]);

  const filteredMembers = useMemo(() => {
    const query = memberQuery.trim().toLowerCase();
    if (!query) return [];
    return memberOptions
      .filter((member) => {
        const haystack = `${member.displayName} ${member.handle}`.toLowerCase();
        return haystack.includes(query);
      })
      .slice(0, 6);
  }, [memberOptions, memberQuery]);

  const internshipsForMember = useMemo(
    () =>
      activeMemberInternships.filter((item) => item.userId === selectedUserId),
    [activeMemberInternships, selectedUserId]
  );

  const selectedMemberInternship = useMemo(
    () => activeMemberInternships.find((item) => item.id === memberInternshipId) ?? null,
    [activeMemberInternships, memberInternshipId]
  );

  const { data: templatePoints = [], isLoading: pointsLoading } = useQuery({
    queryKey: [
      'internship-requests',
      'manual-evaluation',
      'evaluation-points',
      selectedMemberInternship?.internshipId,
    ],
    queryFn: () => fetchManualEvaluationTemplatePoints(selectedMemberInternship!.internshipId),
    enabled: open && !!selectedMemberInternship?.internshipId,
  });

  const pointsByCategory = useMemo(() => {
    const map = new Map<string, typeof templatePoints>();
    for (const point of templatePoints) {
      const list = map.get(point.categoryName) ?? [];
      list.push(point);
      map.set(point.categoryName, list);
    }
    return [...map.entries()].sort((a, b) => a[0].localeCompare(b[0], 'de'));
  }, [templatePoints]);

  useEffect(() => {
    if (!open) return;
    setMemberQuery('');
    setSelectedUserId('');
    setMemberInternshipId('');
    setSelectedPointIds(new Set());
    setStarsByPoint({});
    setCommentByPoint({});
  }, [open]);

  useEffect(() => {
    if (internshipsForMember.length === 1) {
      setMemberInternshipId(internshipsForMember[0].id);
    } else if (
      memberInternshipId &&
      !internshipsForMember.some((item) => item.id === memberInternshipId)
    ) {
      setMemberInternshipId('');
    }
  }, [internshipsForMember, memberInternshipId]);

  useEffect(() => {
    setSelectedPointIds(new Set());
    setStarsByPoint({});
    setCommentByPoint({});
  }, [memberInternshipId]);

  const createMutation = useMutation({
    mutationFn: () => {
      const evaluations = [...selectedPointIds].map((evaluationPointId) => ({
        evaluationPointId,
        stars: starsByPoint[evaluationPointId] ?? 0,
        comment: commentByPoint[evaluationPointId]?.trim() || null,
      }));
      return createManualTrainingEvaluation({
        memberInternshipId,
        evaluations,
      });
    },
    onSuccess: (result) => {
      queryClient.invalidateQueries({ queryKey: ['internship-requests'] });
      onOpenChange(false);
      if (returnTo) {
        navigate({
          to: '/training/evaluations',
          search: returnTo.search ?? {},
        });
        return;
      }
      navigate({
        to: '/internship/requests/$requestId',
        params: { requestId: result.id },
      });
    },
  });

  const canSubmit =
    !!memberInternshipId &&
    selectedPointIds.size > 0 &&
    [...selectedPointIds].every((pointId) => (starsByPoint[pointId] ?? 0) >= 1);

  const togglePoint = (pointId: string, checked: boolean) => {
    setSelectedPointIds((prev) => {
      const next = new Set(prev);
      if (checked) next.add(pointId);
      else next.delete(pointId);
      return next;
    });
    if (!checked) {
      setStarsByPoint((prev) => {
        const next = { ...prev };
        delete next[pointId];
        return next;
      });
      setCommentByPoint((prev) => {
        const next = { ...prev };
        delete next[pointId];
        return next;
      });
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Neue Bewertung</DialogTitle>
          <DialogDescription>
            Bewertung direkt als Training erfassen — ohne Schicht oder Einsatz.
          </DialogDescription>
        </DialogHeader>

        <form
          className="space-y-6"
          onSubmit={(event) => {
            event.preventDefault();
            if (!canSubmit) return;
            createMutation.mutate();
          }}
        >
          <div>
            <Label htmlFor="manual-eval-member-search">Mitglied</Label>
            <input
              id="manual-eval-member-search"
              type="text"
              className="mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              value={memberQuery}
              onChange={(event) => {
                setMemberQuery(event.target.value);
                setSelectedUserId('');
                setMemberInternshipId('');
              }}
              disabled={Boolean(selectedUserId)}
              placeholder="Name oder Kennung suchen..."
            />
            {memberQuery.trim() && !selectedUserId && (
              <div className="mt-2 max-h-40 overflow-y-auto rounded-xl border border-border/70">
                {filteredMembers.length === 0 ? (
                  <p className="px-3 py-2 text-sm text-muted-foreground">
                    Keine passenden aktiven Praktikanten.
                  </p>
                ) : (
                  filteredMembers.map((member) => (
                    <button
                      key={member.userId}
                      type="button"
                      onClick={() => {
                        setSelectedUserId(member.userId);
                        setMemberQuery(member.displayName);
                      }}
                      className="block w-full px-3 py-2 text-left text-sm hover:bg-muted/50"
                    >
                      {member.displayName}
                    </button>
                  ))
                )}
              </div>
            )}
            {selectedUserId && (
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="mt-2"
                onClick={() => {
                  setSelectedUserId('');
                  setMemberQuery('');
                  setMemberInternshipId('');
                }}
              >
                Mitglied ändern
              </Button>
            )}
          </div>

          {selectedUserId && internshipsForMember.length > 1 && (
            <div>
              <Label htmlFor="manual-eval-internship">Praktikum</Label>
              <select
                id="manual-eval-internship"
                className="mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm"
                value={memberInternshipId}
                onChange={(event) => setMemberInternshipId(event.target.value)}
                required
              >
                <option value="">Praktikum auswählen</option>
                {internshipsForMember.map((item: ManualEvaluationMemberInternshipItem) => (
                  <option key={item.id} value={item.id}>
                    {item.internshipName}
                  </option>
                ))}
              </select>
            </div>
          )}

          {selectedMemberInternship && (
            <div className="rounded-xl border border-border/70 bg-muted/20 px-4 py-3 text-sm">
              <span className="text-muted-foreground">Praktikum:</span>{' '}
              <span className="font-medium">{selectedMemberInternship.internshipName}</span>
              <span className="mx-2 text-muted-foreground">·</span>
              <span className="text-muted-foreground">Modus:</span>{' '}
              <span className="font-medium">Training</span>
            </div>
          )}

          {memberInternshipId && (
            <div className="space-y-4">
              <div>
                <h3 className="text-sm font-medium">Bewertungspunkte</h3>
                <p className="mt-1 text-xs text-muted-foreground">
                  Punkte auswählen und mit 1–5 Sternen bewerten.
                </p>
              </div>

              {pointsLoading ? (
                <div className="flex items-center gap-2 text-sm text-muted-foreground">
                  <Loader2 className="h-4 w-4 animate-spin" />
                  Bewertungspunkte werden geladen...
                </div>
              ) : templatePoints.length === 0 ? (
                <p className="text-sm text-muted-foreground">
                  Für dieses Praktikum sind keine Bewertungspunkte hinterlegt.
                </p>
              ) : (
                pointsByCategory.map(([categoryName, points]) => (
                  <div key={categoryName} className="space-y-3">
                    <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                      {categoryName}
                    </p>
                    {points.map((point) => {
                      const selected = selectedPointIds.has(point.evaluationPointId);
                      return (
                        <div
                          key={point.evaluationPointId}
                          className="rounded-xl border border-border bg-card px-4 py-3.5"
                        >
                          <label className="flex items-start gap-3">
                            <input
                              type="checkbox"
                              className="mt-1 h-4 w-4 rounded border border-input"
                              checked={selected}
                              onChange={(event) =>
                                togglePoint(point.evaluationPointId, event.target.checked)
                              }
                            />
                            <span className="min-w-0 flex-1">
                              <span className="font-medium">{point.pointName}</span>
                              {point.pointDescription && (
                                <span className="mt-1 block text-xs text-muted-foreground">
                                  {point.pointDescription}
                                </span>
                              )}
                            </span>
                          </label>
                          {selected && (
                            <div className="mt-3 space-y-3 border-t border-border pt-3 pl-7">
                              <div>
                                <Label className="text-xs text-muted-foreground">Bewertung</Label>
                                <div className="mt-1">
                                  <StarRatingInput
                                    value={starsByPoint[point.evaluationPointId] ?? 0}
                                    onChange={(stars) =>
                                      setStarsByPoint((prev) => ({
                                        ...prev,
                                        [point.evaluationPointId]: stars,
                                      }))
                                    }
                                  />
                                </div>
                              </div>
                              <div>
                                <Label
                                  htmlFor={`manual-comment-${point.evaluationPointId}`}
                                  className="text-xs text-muted-foreground"
                                >
                                  Kommentar (optional)
                                </Label>
                                <Input
                                  id={`manual-comment-${point.evaluationPointId}`}
                                  className="mt-1"
                                  value={commentByPoint[point.evaluationPointId] ?? ''}
                                  onChange={(event) =>
                                    setCommentByPoint((prev) => ({
                                      ...prev,
                                      [point.evaluationPointId]: event.target.value,
                                    }))
                                  }
                                />
                              </div>
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                ))
              )}
            </div>
          )}

          {createMutation.isError && (
            <p className="text-sm text-destructive">{(createMutation.error as Error).message}</p>
          )}

          <div className="flex justify-end gap-2">
            <DialogClose asChild>
              <Button type="button" variant="outline">
                Abbrechen
              </Button>
            </DialogClose>
            <Button type="submit" disabled={!canSubmit || createMutation.isPending}>
              {createMutation.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
              Bewertung speichern
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
