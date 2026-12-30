import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AppLayout } from "@/components/AppLayout";
import { KioskCalendarAppearancePicker } from "@/components/KioskCalendarAppearancePicker";
import {
  KioskCalendarIcon,
  normalizeKioskCalendarIcon,
} from "@/components/KioskCalendarIcon";
import { PageHeader } from "@/components/PageHeader";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { fetchGroups, type GroupListItem } from "@/lib/admin-api";
import {
  calendarKeys,
  createCalendar,
  deleteCalendar,
  listCalendarsAdmin,
  refreshCalendar,
  setCalendarAccess,
  updateCalendar,
  type CalendarAccessLevel,
  type CalendarAdminItem,
  type CalendarKind,
} from "@/lib/calendars-api";
import {
  DEFAULT_KIOSK_CALENDAR_COLOR,
  DEFAULT_KIOSK_CALENDAR_ICON,
  normalizeKioskCalendarColor,
} from "@/lib/kiosk-calendar-appearance";
import { cn } from "@/lib/utils";
import {
  AlertTriangle,
  CalendarDays,
  CheckCircle2,
  Loader2,
  Pencil,
  Plus,
  RefreshCw,
  Trash2,
  Users,
} from "lucide-react";

const ACCESS_LABELS: Record<CalendarAccessLevel, string> = {
  read: "Lesen",
  write: "Schreiben",
};

const KIND_LABELS: Record<CalendarKind, string> = {
  internal: "Intern",
  ical: "iCal",
};

type AccessChoice = CalendarAccessLevel | "none";

const TEXTAREA_CLASS =
  "flex w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2";

function formatFetchedAt(iso: string | null): string {
  if (!iso) return "Noch nie geladen";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "—";
  return d.toLocaleString("de-LU", { dateStyle: "short", timeStyle: "short" });
}

function KindChoice({
  value,
  onChange,
}: {
  value: CalendarKind;
  onChange: (v: CalendarKind) => void;
}) {
  const options: Array<{ id: CalendarKind; label: string; hint: string }> = [
    {
      id: "internal",
      label: "Eigener Kalender",
      hint: "Termine werden in Oscar angelegt und bearbeitet.",
    },
    {
      id: "ical",
      label: "Externer iCal-Kalender",
      hint: "Termine werden von einer iCal-URL gelesen (nur lesbar).",
    },
  ];
  return (
    <div
      className="grid gap-2 sm:grid-cols-2"
      role="radiogroup"
      aria-label="Kalenderart"
    >
      {options.map((o) => (
        <button
          key={o.id}
          type="button"
          role="radio"
          aria-checked={value === o.id}
          onClick={() => onChange(o.id)}
          className={cn(
            "rounded-md border p-3 text-left transition-colors",
            value === o.id
              ? "border-primary bg-primary/10"
              : "border-border hover:bg-muted/40",
          )}
        >
          <div className="text-sm font-medium">{o.label}</div>
          <div className="text-xs text-muted-foreground">{o.hint}</div>
        </button>
      ))}
    </div>
  );
}

function CalendarFormDialog({
  calendar,
  open,
  onOpenChange,
}: {
  calendar: CalendarAdminItem | null;
  open: boolean;
  onOpenChange: (v: boolean) => void;
}) {
  const queryClient = useQueryClient();
  const isEdit = calendar != null;
  // Parent remounts the dialog (via `key`) on every open, so initial state is enough.
  const [kind, setKind] = useState<CalendarKind>(calendar?.kind ?? "internal");
  const [name, setName] = useState(calendar?.name ?? "");
  const [description, setDescription] = useState(calendar?.description ?? "");
  const [url, setUrl] = useState(calendar?.url ?? "");
  const [color, setColor] = useState(
    calendar
      ? normalizeKioskCalendarColor(calendar.color)
      : DEFAULT_KIOSK_CALENDAR_COLOR,
  );
  const [icon, setIcon] = useState<string>(
    calendar
      ? normalizeKioskCalendarIcon(calendar.icon)
      : DEFAULT_KIOSK_CALENDAR_ICON,
  );

  const saveMut = useMutation({
    mutationFn: async () => {
      if (!name.trim()) throw new Error("Name erforderlich");
      if (kind === "ical" && !url.trim().startsWith("https://"))
        throw new Error("HTTPS-URL erforderlich");
      const payload = {
        name: name.trim(),
        description: description.trim() === "" ? null : description.trim(),
        color: normalizeKioskCalendarColor(color),
        icon: normalizeKioskCalendarIcon(icon),
        ...(kind === "ical" ? { url: url.trim() } : {}),
      };
      if (isEdit && calendar) return updateCalendar(calendar.id, payload);
      return createCalendar({ ...payload, kind });
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: calendarKeys.all });
      queryClient.invalidateQueries({ queryKey: calendarKeys.admin.all });
      queryClient.invalidateQueries({ queryKey: ["admin", "kiosk-calendars"] });
      onOpenChange(false);
    },
  });

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {isEdit ? "Kalender bearbeiten" : "Kalender anlegen"}
          </DialogTitle>
        </DialogHeader>
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            saveMut.mutate();
          }}
        >
          {isEdit ? (
            <p className="text-sm text-muted-foreground">
              Art: <Badge variant="secondary">{KIND_LABELS[kind]}</Badge>
            </p>
          ) : (
            <KindChoice value={kind} onChange={setKind} />
          )}
          <div>
            <Label htmlFor="calendar-name">Name *</Label>
            <Input
              id="calendar-name"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="z. B. Ausbildung"
              required
              maxLength={120}
            />
          </div>
          {kind === "ical" ? (
            <div>
              <Label htmlFor="calendar-url">iCal-URL (HTTPS) *</Label>
              <Input
                id="calendar-url"
                value={url}
                onChange={(e) => setUrl(e.target.value)}
                placeholder="https://calendar.google.com/calendar/ical/..."
                required
                maxLength={2000}
              />
              <p className="mt-1 text-xs text-muted-foreground">
                Geheime Adresse im iCal-Format aus Google Kalender oder einem
                anderen Anbieter. Der Kalender wird regelmäßig neu geladen und
                ist in Oscar nur lesbar.
              </p>
            </div>
          ) : null}
          <div>
            <Label htmlFor="calendar-description">Beschreibung</Label>
            <textarea
              id="calendar-description"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              rows={2}
              maxLength={2000}
              className={TEXTAREA_CLASS}
            />
          </div>
          <KioskCalendarAppearancePicker
            color={color}
            icon={icon}
            onColorChange={setColor}
            onIconChange={setIcon}
          />
          {saveMut.isError ? (
            <p className="text-sm text-destructive">
              {saveMut.error instanceof Error
                ? saveMut.error.message
                : "Fehler"}
            </p>
          ) : null}
          <div className="flex justify-end gap-2">
            <DialogClose asChild>
              <Button type="button" variant="outline">
                Abbrechen
              </Button>
            </DialogClose>
            <Button type="submit" disabled={saveMut.isPending}>
              {saveMut.isPending ? (
                <Loader2 className="mr-2 h-4 w-4 animate-spin" />
              ) : null}
              Speichern
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function AccessDialog({
  calendar,
  open,
  onOpenChange,
}: {
  calendar: CalendarAdminItem | null;
  open: boolean;
  onOpenChange: (v: boolean) => void;
}) {
  const queryClient = useQueryClient();
  const readOnlyKind = calendar?.kind === "ical";
  // Parent remounts the dialog (via `key`) on every open, so initial state is enough.
  const [choices, setChoices] = useState<Record<string, AccessChoice>>(() => {
    const initial: Record<string, AccessChoice> = {};
    for (const g of calendar?.groups ?? []) initial[g.groupId] = g.accessLevel;
    return initial;
  });

  // Same key as /admin/groups so both pages share one cache entry.
  const groupsQuery = useQuery({
    queryKey: ["admin", "groups"],
    queryFn: fetchGroups,
    enabled: open,
  });

  const saveMut = useMutation({
    mutationFn: async () => {
      if (!calendar) throw new Error("Kein Kalender gewählt");
      const groups = Object.entries(choices)
        .filter(
          (entry): entry is [string, CalendarAccessLevel] =>
            entry[1] !== "none",
        )
        .map(([groupId, accessLevel]) => ({ groupId, accessLevel }));
      return setCalendarAccess(calendar.id, groups);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: calendarKeys.all });
      queryClient.invalidateQueries({ queryKey: calendarKeys.admin.all });
      onOpenChange(false);
    },
  });

  const sortedGroups = useMemo(() => {
    const groups: GroupListItem[] = groupsQuery.data ?? [];
    return [...groups].sort((a, b) => a.name.localeCompare(b.name, "de"));
  }, [groupsQuery.data]);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[85vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle>Zugriff: {calendar?.name ?? ""}</DialogTitle>
        </DialogHeader>
        <p className="text-sm text-muted-foreground">
          {readOnlyKind
            ? 'Zugriff wird Gruppen erteilt. Externe Kalender sind nur lesbar; „Lesen" zeigt den Kalender den Mitgliedern der Gruppe an.'
            : 'Zugriff wird Gruppen erteilt. Mitglieder einer Gruppe mit „Schreiben" können Termine anlegen, ändern und löschen; „Lesen" zeigt den Kalender nur an.'}
        </p>
        {groupsQuery.isLoading ? (
          <div className="flex items-center gap-2 py-6 text-sm text-muted-foreground">
            <Loader2 className="h-4 w-4 animate-spin" /> Gruppen werden geladen
            …
          </div>
        ) : groupsQuery.isError ? (
          <p className="text-sm text-destructive">
            {groupsQuery.error instanceof Error
              ? groupsQuery.error.message
              : "Gruppen konnten nicht geladen werden"}
          </p>
        ) : (
          <form
            className="space-y-4"
            onSubmit={(e) => {
              e.preventDefault();
              saveMut.mutate();
            }}
          >
            <ul className="divide-y divide-border rounded-md border border-border">
              {sortedGroups.map((g) => {
                const selectId = `access-${g.id}`;
                return (
                  <li
                    key={g.id}
                    className="flex items-center justify-between gap-3 px-3 py-2"
                  >
                    <Label
                      htmlFor={selectId}
                      className="min-w-0 flex-1 truncate font-normal"
                    >
                      {g.name}
                      {g.parentName ? (
                        <span className="ml-1 text-xs text-muted-foreground">
                          ({g.parentName})
                        </span>
                      ) : null}
                    </Label>
                    <select
                      id={selectId}
                      value={choices[g.id] ?? "none"}
                      onChange={(e) =>
                        setChoices((prev) => ({
                          ...prev,
                          [g.id]: e.target.value as AccessChoice,
                        }))
                      }
                      className="h-9 rounded-md border border-input bg-background px-2 text-sm"
                    >
                      <option value="none">Kein Zugriff</option>
                      <option value="read">Lesen</option>
                      {!readOnlyKind ? (
                        <option value="write">Schreiben</option>
                      ) : null}
                    </select>
                  </li>
                );
              })}
              {sortedGroups.length === 0 ? (
                <li className="px-3 py-6 text-center text-sm text-muted-foreground">
                  Keine Gruppen vorhanden.
                </li>
              ) : null}
            </ul>
            {saveMut.isError ? (
              <p className="text-sm text-destructive">
                {saveMut.error instanceof Error
                  ? saveMut.error.message
                  : "Fehler"}
              </p>
            ) : null}
            <div className="flex justify-end gap-2">
              <DialogClose asChild>
                <Button type="button" variant="outline">
                  Abbrechen
                </Button>
              </DialogClose>
              <Button type="submit" disabled={saveMut.isPending}>
                {saveMut.isPending ? (
                  <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                ) : null}
                Speichern
              </Button>
            </div>
          </form>
        )}
      </DialogContent>
    </Dialog>
  );
}

function CalendarRow({
  calendar,
  onEdit,
  onAccess,
}: {
  calendar: CalendarAdminItem;
  onEdit: () => void;
  onAccess: () => void;
}) {
  const queryClient = useQueryClient();
  const invalidate = () => {
    queryClient.invalidateQueries({ queryKey: calendarKeys.all });
    queryClient.invalidateQueries({ queryKey: calendarKeys.admin.all });
    queryClient.invalidateQueries({ queryKey: ["admin", "kiosk-calendars"] });
  };
  const deleteMut = useMutation({
    mutationFn: () => deleteCalendar(calendar.id),
    onSuccess: invalidate,
  });
  const refreshMut = useMutation({
    mutationFn: () => refreshCalendar(calendar.id),
    onSuccess: invalidate,
  });
  const color = normalizeKioskCalendarColor(calendar.color);
  const isIcal = calendar.kind === "ical";

  return (
    <tr className="border-b border-border last:border-0 hover:bg-muted/30">
      <td className="px-5 py-3.5">
        <div className="flex items-center gap-2.5 font-medium">
          <span
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-border/80"
            style={{ backgroundColor: `${color}22`, color }}
          >
            <KioskCalendarIcon icon={calendar.icon} className="h-4 w-4" />
          </span>
          <div className="min-w-0">
            <div>{calendar.name}</div>
            {calendar.description ? (
              <div
                className="truncate text-xs font-normal text-muted-foreground"
                title={calendar.description}
              >
                {calendar.description}
              </div>
            ) : null}
            {isIcal && calendar.url ? (
              <div
                className="max-w-[28rem] truncate font-mono text-[11px] font-normal text-muted-foreground"
                title={calendar.url}
              >
                {calendar.url}
              </div>
            ) : null}
          </div>
        </div>
      </td>
      <td className="px-5 py-3.5">
        <Badge variant={isIcal ? "secondary" : "outline"}>
          {KIND_LABELS[calendar.kind]}
        </Badge>
      </td>
      <td className="px-5 py-3.5">
        {calendar.groups.length === 0 ? (
          <span className="text-sm text-muted-foreground">Keine Gruppe</span>
        ) : (
          <div className="flex flex-wrap gap-1">
            {calendar.groups.map((g) => (
              <Badge
                key={g.groupId}
                variant={g.accessLevel === "write" ? "default" : "secondary"}
              >
                {g.groupName} · {ACCESS_LABELS[g.accessLevel]}
              </Badge>
            ))}
          </div>
        )}
      </td>
      <td className="px-5 py-3.5">
        {isIcal ? (
          <div className="flex items-center gap-2 text-xs text-muted-foreground">
            {calendar.lastError ? (
              <span
                className="flex items-center gap-1 text-destructive"
                title={calendar.lastError}
              >
                <AlertTriangle className="h-3.5 w-3.5" /> Fehler
              </span>
            ) : calendar.fetchedAt ? (
              <span className="flex items-center gap-1 text-emerald-600 dark:text-emerald-400">
                <CheckCircle2 className="h-3.5 w-3.5" /> OK
              </span>
            ) : null}
            <span>{formatFetchedAt(calendar.fetchedAt)}</span>
            <Button
              size="icon"
              variant="ghost"
              className="h-7 w-7"
              aria-label="Jetzt neu laden"
              title="Jetzt neu laden"
              onClick={() => refreshMut.mutate()}
              disabled={refreshMut.isPending}
            >
              <RefreshCw
                className={cn(
                  "h-3.5 w-3.5",
                  refreshMut.isPending && "animate-spin",
                )}
              />
            </Button>
          </div>
        ) : (
          <span className="text-xs text-muted-foreground">—</span>
        )}
      </td>
      <td className="px-5 py-3.5 text-right">
        <div className="flex justify-end gap-1">
          <Button
            size="icon"
            variant="ghost"
            className="h-8 w-8"
            aria-label="Zugriff verwalten"
            onClick={onAccess}
          >
            <Users className="h-4 w-4" />
          </Button>
          <Button
            size="icon"
            variant="ghost"
            className="h-8 w-8"
            aria-label="Bearbeiten"
            onClick={onEdit}
          >
            <Pencil className="h-4 w-4" />
          </Button>
          <Button
            size="icon"
            variant="ghost"
            className="h-8 w-8 text-destructive"
            aria-label="Löschen"
            onClick={() => {
              const question = isIcal
                ? `Externen Kalender „${calendar.name}" entfernen? Er wird auch von Kiosk-Anzeigen entfernt.`
                : `Kalender „${calendar.name}" und alle seine Termine unwiderruflich löschen?`;
              if (window.confirm(question)) deleteMut.mutate();
            }}
            disabled={deleteMut.isPending}
          >
            {deleteMut.isPending ? (
              <Loader2 className="h-4 w-4 animate-spin" />
            ) : (
              <Trash2 className="h-4 w-4" />
            )}
          </Button>
        </div>
      </td>
    </tr>
  );
}

export function AdminCalendarsPage() {
  const [formOpen, setFormOpen] = useState(false);
  const [accessOpen, setAccessOpen] = useState(false);
  const [selected, setSelected] = useState<CalendarAdminItem | null>(null);
  // Bumped on every open so the dialogs remount with fresh form state.
  const [dialogKey, setDialogKey] = useState(0);

  function openForm(calendar: CalendarAdminItem | null) {
    setSelected(calendar);
    setDialogKey((k) => k + 1);
    setFormOpen(true);
  }

  function openAccess(calendar: CalendarAdminItem) {
    setSelected(calendar);
    setDialogKey((k) => k + 1);
    setAccessOpen(true);
  }

  const {
    data: calendars = [],
    isLoading,
    isError,
    error,
  } = useQuery({
    queryKey: calendarKeys.admin.list(),
    queryFn: listCalendarsAdmin,
  });

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader
          title="Kalender"
          action={
            <Button onClick={() => openForm(null)}>
              <Plus className="mr-2 h-4 w-4" />
              Kalender anlegen
            </Button>
          }
        />

        <CalendarFormDialog
          key={`form-${dialogKey}`}
          calendar={selected}
          open={formOpen}
          onOpenChange={setFormOpen}
        />
        <AccessDialog
          key={`access-${dialogKey}`}
          calendar={selected}
          open={accessOpen}
          onOpenChange={setAccessOpen}
        />

        {isLoading ? (
          <div className="flex items-center justify-center gap-2 py-12">
            <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
            <span className="text-sm text-muted-foreground">
              Kalender werden geladen …
            </span>
          </div>
        ) : isError ? (
          <Card>
            <CardContent className="py-10 text-center text-sm text-destructive">
              {error instanceof Error
                ? error.message
                : "Kalender konnten nicht geladen werden"}
            </CardContent>
          </Card>
        ) : (
          <Card className="overflow-hidden">
            <CardContent className="p-0">
              <div className="overflow-x-auto">
                <table className="w-full min-w-[860px] text-sm">
                  <thead>
                    <tr className="border-b border-border bg-muted/40">
                      <th className="px-5 py-3 text-left font-medium">
                        Kalender
                      </th>
                      <th className="px-5 py-3 text-left font-medium">Typ</th>
                      <th className="px-5 py-3 text-left font-medium">
                        Gruppen
                      </th>
                      <th className="px-5 py-3 text-left font-medium">
                        Status
                      </th>
                      <th className="w-32 px-5 py-3 text-right font-medium">
                        Aktionen
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {calendars.length === 0 ? (
                      <tr>
                        <td
                          colSpan={5}
                          className="px-5 py-12 text-center text-muted-foreground"
                        >
                          <CalendarDays className="mx-auto mb-2 h-8 w-8 opacity-40" />
                          Noch keine Kalender. Lege den ersten an.
                        </td>
                      </tr>
                    ) : (
                      calendars.map((c) => (
                        <CalendarRow
                          key={c.id}
                          calendar={c}
                          onEdit={() => openForm(c)}
                          onAccess={() => openAccess(c)}
                        />
                      ))
                    )}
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
