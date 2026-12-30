import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  activityKeys,
  fetchActivityCategories,
  fetchActivityGroups,
  type SurveyState,
} from "@/lib/activities-api";
import {
  SELECT_CLASS,
  groupSelectOptions,
  type ActivityFormValues,
} from "@/lib/activity-form";
import { Loader2 } from "lucide-react";

const TEXTAREA_CLASS =
  "flex w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 disabled:opacity-60";

export function ActivityForm({
  values,
  onChange,
  onSubmit,
  onCancel,
  pending,
  error,
  submitLabel,
  surveyState = "not_started",
}: {
  values: ActivityFormValues;
  onChange: (next: ActivityFormValues) => void;
  onSubmit: () => void;
  onCancel: () => void;
  pending: boolean;
  error: string | null;
  submitLabel: string;
  /** The scheduled survey start can only be changed while no survey has run yet. */
  surveyState?: SurveyState;
}) {
  const [touched, setTouched] = useState(false);
  const categoriesQuery = useQuery({
    queryKey: activityKeys.categories,
    queryFn: fetchActivityCategories,
    staleTime: 60_000,
  });
  const groupsQuery = useQuery({
    queryKey: activityKeys.groups,
    queryFn: fetchActivityGroups,
    staleTime: 60_000,
  });

  const categories = (categoriesQuery.data ?? []).filter(
    (c) => c.isActive || c.id === values.categoryId,
  );
  const groups = groupSelectOptions(groupsQuery.data ?? []);
  const surveyLocked = surveyState !== "not_started";

  const set = <K extends keyof ActivityFormValues>(
    key: K,
    value: ActivityFormValues[K],
  ) => {
    setTouched(true);
    onChange({ ...values, [key]: value });
  };

  return (
    <form
      className="space-y-5"
      onSubmit={(e) => {
        e.preventDefault();
        onSubmit();
      }}
    >
      <div className="grid gap-4 sm:grid-cols-2">
        <div className="space-y-1.5">
          <Label htmlFor="activity-category">Kategorie</Label>
          <select
            id="activity-category"
            className={SELECT_CLASS}
            value={values.categoryId}
            onChange={(e) => set("categoryId", e.target.value)}
            disabled={pending || categoriesQuery.isLoading}
            required
          >
            <option value="">Bitte wählen…</option>
            {categories.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
                {c.isActive ? "" : " (deaktiviert)"}
              </option>
            ))}
          </select>
        </div>
        <div className="space-y-1.5">
          <Label htmlFor="activity-group">Gruppe</Label>
          <select
            id="activity-group"
            className={SELECT_CLASS}
            value={values.groupId}
            onChange={(e) => set("groupId", e.target.value)}
            disabled={pending || groupsQuery.isLoading}
            required
          >
            <option value="">Bitte wählen…</option>
            {groups.map((g) => (
              <option key={g.id} value={g.id}>
                {g.label}
              </option>
            ))}
          </select>
        </div>
      </div>

      <div className="grid gap-4 sm:grid-cols-2">
        <div className="space-y-1.5">
          <Label htmlFor="activity-start">Beginn</Label>
          <Input
            id="activity-start"
            type="datetime-local"
            value={values.start}
            onChange={(e) => set("start", e.target.value)}
            disabled={pending}
            required
          />
        </div>
        <div className="space-y-1.5">
          <Label htmlFor="activity-end">Ende</Label>
          <Input
            id="activity-end"
            type="datetime-local"
            value={values.end}
            onChange={(e) => set("end", e.target.value)}
            disabled={pending}
            required
          />
        </div>
      </div>

      <div className="space-y-1.5">
        <Label htmlFor="activity-description">Beschreibung</Label>
        <textarea
          id="activity-description"
          className={TEXTAREA_CLASS}
          rows={5}
          value={values.description}
          onChange={(e) => set("description", e.target.value)}
          disabled={pending}
          placeholder="Optional"
        />
      </div>

      <div className="space-y-1.5">
        <Label htmlFor="activity-survey-opens">
          Umfrage automatisch starten am
        </Label>
        <Input
          id="activity-survey-opens"
          type="datetime-local"
          value={values.surveyOpensAt}
          onChange={(e) => set("surveyOpensAt", e.target.value)}
          disabled={pending || surveyLocked}
        />
        <p className="text-xs text-muted-foreground">
          {surveyLocked
            ? "Die Umfrage wurde bereits gestartet; der automatische Start kann nicht mehr geändert werden."
            : "Optional. Leer lassen, um die Umfrage manuell zu starten."}
        </p>
      </div>

      {error ? (
        <p className="text-sm text-destructive" role="alert">
          {error}
        </p>
      ) : null}

      <div className="flex justify-end gap-2">
        <Button
          type="button"
          variant="outline"
          onClick={onCancel}
          disabled={pending}
        >
          Abbrechen
        </Button>
        <Button
          type="submit"
          disabled={pending || (!touched && submitLabel !== "Erstellen")}
        >
          {pending ? <Loader2 className="mr-2 h-4 w-4 animate-spin" /> : null}
          {submitLabel}
        </Button>
      </div>
    </form>
  );
}
