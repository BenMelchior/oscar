import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AppLayout } from "@/components/AppLayout";
import { PageHeader } from "@/components/PageHeader";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { fetchUnits } from "@/lib/api";
import {
  alarmFeedbackRuleKeys,
  createAlarmFeedbackRule,
  deleteAlarmFeedbackRule,
  fetchAlarmFeedbackRules,
  updateAlarmFeedbackRule,
  type AlarmFeedbackRule,
} from "@/lib/alarm-feedback-rules-api";
import { Loader2, Pencil, Trash2 } from "lucide-react";

/** Shared with the other unit pickers so the list is fetched once. */
const UNITS_QUERY_KEY = ["units"] as const;

export function AdminAlarmFeedbackRulesPage() {
  const queryClient = useQueryClient();
  const [createOpen, setCreateOpen] = useState(false);
  const [editRule, setEditRule] = useState<AlarmFeedbackRule | null>(null);
  const [deleteRule, setDeleteRule] = useState<AlarmFeedbackRule | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const [rowError, setRowError] = useState<string | null>(null);

  const { data: rules = [], isLoading } = useQuery({
    queryKey: alarmFeedbackRuleKeys.all,
    queryFn: fetchAlarmFeedbackRules,
  });
  const invalidate = () =>
    queryClient.invalidateQueries({ queryKey: alarmFeedbackRuleKeys.all });

  const toggleMutation = useMutation({
    mutationFn: ({ id, isActive }: { id: string; isActive: boolean }) =>
      updateAlarmFeedbackRule(id, { isActive }),
    onSuccess: () => {
      setRowError(null);
      invalidate();
    },
    onError: (err: Error) => setRowError(err.message),
  });

  const deleteMutation = useMutation({
    mutationFn: () => {
      if (!deleteRule) throw new Error("Keine Regel ausgewählt");
      return deleteAlarmFeedbackRule(deleteRule.id);
    },
    onSuccess: () => {
      setDeleteRule(null);
      setDeleteError(null);
      invalidate();
    },
    onError: (err: Error) => setDeleteError(err.message),
  });

  const closeDeleteDialog = (open: boolean) => {
    if (!open) {
      setDeleteRule(null);
      setDeleteError(null);
    }
  };

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Rückmeldung nach Stichwort"
          action={
            <Button onClick={() => setCreateOpen(true)}>Neue Regel</Button>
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
                  <th className="px-4 py-3 text-left font-medium">Stichwort</th>
                  <th className="px-4 py-3 text-left font-medium">Einheiten</th>
                  <th className="px-4 py-3 text-left font-medium">Aktiv</th>
                  <th className="px-4 py-3 text-right font-medium">Aktionen</th>
                </tr>
              </thead>
              <tbody>
                {isLoading ? (
                  <tr>
                    <td className="px-4 py-6 text-muted-foreground" colSpan={4}>
                      Lade Regeln...
                    </td>
                  </tr>
                ) : rules.length === 0 ? (
                  <tr>
                    <td className="px-4 py-6 text-muted-foreground" colSpan={4}>
                      Keine Regeln vorhanden.
                    </td>
                  </tr>
                ) : (
                  rules.map((rule) => (
                    <tr key={rule.id} className="border-t hover:bg-muted/20">
                      <td className="px-4 py-3 font-medium">
                        {rule.keyword}
                        {!rule.isActive ? (
                          <Badge variant="secondary" className="ml-2">
                            Deaktiviert
                          </Badge>
                        ) : null}
                      </td>
                      <td className="px-4 py-3">
                        <div className="flex flex-wrap gap-1">
                          {rule.units.map((unit) => (
                            <Badge key={unit.id} variant="outline">
                              {unit.name}
                            </Badge>
                          ))}
                        </div>
                      </td>
                      <td className="px-4 py-3">
                        <Switch
                          checked={rule.isActive}
                          aria-label={`${rule.keyword} ${rule.isActive ? "deaktivieren" : "aktivieren"}`}
                          disabled={toggleMutation.isPending}
                          onCheckedChange={(checked) =>
                            toggleMutation.mutate({
                              id: rule.id,
                              isActive: checked,
                            })
                          }
                        />
                      </td>
                      <td className="px-4 py-3 text-right space-x-2 whitespace-nowrap">
                        <Button
                          size="icon"
                          variant="ghost"
                          className="h-8 w-8"
                          aria-label={`${rule.keyword} bearbeiten`}
                          onClick={() => setEditRule(rule)}
                        >
                          <Pencil className="h-4 w-4" />
                        </Button>
                        <Button
                          size="icon"
                          variant="destructive"
                          className="h-8 w-8"
                          aria-label={`${rule.keyword} löschen`}
                          onClick={() => {
                            setDeleteError(null);
                            setDeleteRule(rule);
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

        {createOpen ? (
          <RuleDialog rule={null} onClose={() => setCreateOpen(false)} />
        ) : null}
        {editRule ? (
          <RuleDialog
            key={editRule.id}
            rule={editRule}
            onClose={() => setEditRule(null)}
          />
        ) : null}

        <Dialog open={!!deleteRule} onOpenChange={closeDeleteDialog}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Regel löschen</DialogTitle>
              <DialogDescription>
                {deleteRule ? (
                  <>
                    Soll die Regel für das Stichwort &quot;{deleteRule.keyword}
                    &quot; wirklich gelöscht werden? Bereits gestartete
                    Rückmeldungen bleiben bestehen.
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

/** Create (`rule` null) or edit a rule: keyword plus the units it applies to. */
function RuleDialog({
  rule,
  onClose,
}: {
  rule: AlarmFeedbackRule | null;
  onClose: () => void;
}) {
  const queryClient = useQueryClient();
  const [keyword, setKeyword] = useState(rule?.keyword ?? "");
  const [unitIds, setUnitIds] = useState<Set<string>>(
    () => new Set(rule?.units.map((u) => u.id) ?? []),
  );
  const {
    data: units = [],
    isLoading: unitsLoading,
    error: unitsError,
  } = useQuery({
    queryKey: UNITS_QUERY_KEY,
    queryFn: fetchUnits,
  });

  const saveMutation = useMutation({
    mutationFn: () => {
      const payload = { keyword, unitIds: [...unitIds] };
      return rule
        ? updateAlarmFeedbackRule(rule.id, payload)
        : createAlarmFeedbackRule(payload);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: alarmFeedbackRuleKeys.all });
      onClose();
    },
  });

  const toggleUnit = (id: string) =>
    setUnitIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>
            {rule ? "Regel bearbeiten" : "Regel erstellen"}
          </DialogTitle>
        </DialogHeader>
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            saveMutation.mutate();
          }}
        >
          <div className="space-y-2">
            <Label htmlFor="rule-keyword">Einsatzstichwort</Label>
            <Input
              id="rule-keyword"
              value={keyword}
              onChange={(e) => setKeyword(e.target.value)}
              placeholder="z.B. B3 Y"
              maxLength={100}
            />
          </div>
          <div className="space-y-2">
            <Label>Einheiten</Label>
            <div className="max-h-56 overflow-y-auto rounded-lg border border-border p-2 text-sm">
              {unitsLoading ? (
                <p className="px-1 py-1 text-muted-foreground">
                  Lade Einheiten...
                </p>
              ) : unitsError instanceof Error ? (
                <p className="px-1 py-1 text-destructive" role="alert">
                  Einheiten konnten nicht geladen werden: {unitsError.message}
                </p>
              ) : (
                units.map((u) => (
                  <label
                    key={u.id}
                    className="flex cursor-pointer items-center gap-2 rounded px-1 py-1 hover:bg-muted/50"
                  >
                    <input
                      type="checkbox"
                      checked={unitIds.has(u.id)}
                      onChange={() => toggleUnit(u.id)}
                    />
                    <span>
                      {u.name}
                      {u.entityName ? (
                        <span className="ml-1 text-muted-foreground">
                          ({u.entityName})
                        </span>
                      ) : null}
                    </span>
                  </label>
                ))
              )}
            </div>
          </div>
          {saveMutation.error instanceof Error ? (
            <p className="text-sm text-destructive" role="alert">
              {saveMutation.error.message}
            </p>
          ) : null}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              Abbrechen
            </Button>
            <Button
              type="submit"
              disabled={
                !keyword.trim() || unitIds.size === 0 || saveMutation.isPending
              }
            >
              {saveMutation.isPending && (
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
