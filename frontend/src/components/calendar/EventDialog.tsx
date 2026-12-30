import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { RecurringScopeDialog } from "@/components/calendar/RecurringScopeDialog";
import { KioskCalendarIcon } from "@/components/KioskCalendarIcon";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import {
  calendarKeys,
  createCalendarEvent,
  deleteCalendarEvent,
  updateCalendarEvent,
  type CalendarEvent,
  type CalendarListItem,
  type EditScope,
  type RecurrenceFreq,
  type RecurrenceRule,
  type RecurrenceWeekday,
  type UpsertEventPayload,
} from "@/lib/calendars-api";
import {
  addDays,
  dateInputToEndOfDayIso,
  dateInputToNoonIso,
  dateTimeInputToIso,
  parseDateKey,
  toDateInput,
  toDateTimeInput,
} from "@/lib/calendar-dates";
import { normalizeKioskCalendarColor } from "@/lib/kiosk-calendar-appearance";
import {
  FREQ_LABELS,
  WEEKDAYS,
  describeRecurrence,
  weekdayOf,
} from "@/lib/recurrence";
import { cn } from "@/lib/utils";
import { ClipboardCheck, Loader2, Repeat, Trash2 } from "lucide-react";

const TEXTAREA_CLASS =
  "flex w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 disabled:opacity-60";
const SELECT_CLASS =
  "flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm disabled:opacity-60";

type RepeatChoice = "none" | RecurrenceFreq;
type EndMode = "never" | "until" | "count";

export interface EventDefaults {
  start: Date;
  end: Date;
  allDay: boolean;
}

interface EventFormState {
  calendarId: string;
  summary: string;
  location: string;
  description: string;
  allDay: boolean;
  start: string;
  end: string;
  repeat: RepeatChoice;
  interval: string;
  weekdays: RecurrenceWeekday[];
  endMode: EndMode;
  until: string;
  count: string;
}

function ruleToForm(
  rule: RecurrenceRule | null | undefined,
): Pick<
  EventFormState,
  "repeat" | "interval" | "weekdays" | "endMode" | "until" | "count"
> {
  if (!rule)
    return {
      repeat: "none",
      interval: "1",
      weekdays: [],
      endMode: "never",
      until: "",
      count: "10",
    };
  return {
    repeat: rule.freq,
    interval: String(rule.interval || 1),
    weekdays: rule.byWeekday,
    endMode: rule.until ? "until" : rule.count ? "count" : "never",
    until: rule.until ? toDateInput(new Date(rule.until)) : "",
    count: rule.count ? String(rule.count) : "10",
  };
}

function initialFormState(
  event: CalendarEvent | null,
  writable: CalendarListItem[],
  defaults: EventDefaults,
): EventFormState {
  if (event) {
    const start = new Date(event.startAt);
    const end = new Date(event.endAt);
    return {
      calendarId: event.calendarId,
      summary: event.summary,
      location: event.location ?? "",
      description: event.description ?? "",
      allDay: event.allDay,
      // All-day end is exclusive on the wire; show the inclusive last day.
      start: event.allDay ? toDateInput(start) : toDateTimeInput(start),
      end: event.allDay ? toDateInput(addDays(end, -1)) : toDateTimeInput(end),
      ...ruleToForm(event.rrule),
    };
  }
  return {
    calendarId: writable[0]?.id ?? "",
    summary: "",
    location: "",
    description: "",
    allDay: defaults.allDay,
    start: defaults.allDay
      ? toDateInput(defaults.start)
      : toDateTimeInput(defaults.start),
    end: defaults.allDay
      ? toDateInput(new Date(defaults.end.getTime() - 1))
      : toDateTimeInput(defaults.end),
    ...ruleToForm(null),
  };
}

function buildRule(form: EventFormState, start: Date): RecurrenceRule | null {
  if (form.repeat === "none") return null;
  const interval = Number.parseInt(form.interval, 10);
  if (!Number.isFinite(interval) || interval < 1 || interval > 99) {
    throw new Error("Wiederholungsintervall muss zwischen 1 und 99 liegen");
  }
  const rule: RecurrenceRule = {
    freq: form.repeat,
    interval,
    byWeekday:
      form.repeat === "weekly"
        ? form.weekdays.length > 0
          ? form.weekdays
          : [weekdayOf(start)]
        : [],
    until: null,
    count: null,
  };
  if (form.endMode === "until") {
    const until = dateInputToEndOfDayIso(form.until);
    if (!until) throw new Error("Enddatum der Wiederholung ungültig");
    if (new Date(until) < start)
      throw new Error("Enddatum der Wiederholung liegt vor dem Beginn");
    rule.until = until;
  } else if (form.endMode === "count") {
    const count = Number.parseInt(form.count, 10);
    if (!Number.isFinite(count) || count < 1 || count > 999)
      throw new Error("Anzahl muss zwischen 1 und 999 liegen");
    rule.count = count;
  }
  return rule;
}

function buildPayload(form: EventFormState): UpsertEventPayload {
  if (!form.summary.trim()) throw new Error("Titel erforderlich");
  const base = {
    summary: form.summary.trim(),
    location: form.location.trim() || null,
    description: form.description.trim() || null,
  };
  if (form.allDay) {
    const startAt = dateInputToNoonIso(form.start);
    const endInclusive = form.end ? dateInputToNoonIso(form.end) : startAt;
    if (!startAt || !endInclusive) throw new Error("Datum ungültig");
    // Exclusive end: the day after the chosen last day.
    const endAt = addDays(new Date(endInclusive), 1).toISOString();
    const startDay = parseDateKey(form.start) ?? new Date(startAt);
    return {
      ...base,
      startAt,
      endAt,
      allDay: true,
      rrule: buildRule(form, startDay),
    };
  }
  const startAt = dateTimeInputToIso(form.start);
  const endAt = dateTimeInputToIso(form.end);
  if (!startAt || !endAt) throw new Error("Datum/Uhrzeit ungültig");
  if (new Date(endAt) <= new Date(startAt))
    throw new Error("Ende muss nach dem Beginn liegen");
  return {
    ...base,
    startAt,
    endAt,
    allDay: false,
    rrule: buildRule(form, new Date(startAt)),
  };
}

function RecurrenceFields({
  form,
  onChange,
  disabled,
  start,
}: {
  form: EventFormState;
  onChange: (patch: Partial<EventFormState>) => void;
  disabled: boolean;
  start: Date | null;
}) {
  const preview = (() => {
    if (form.repeat === "none" || !start) return null;
    try {
      const rule = buildRule(form, start);
      return rule ? describeRecurrence(rule, start) : null;
    } catch {
      return null;
    }
  })();

  return (
    <div className="space-y-3 rounded-md border border-border p-3">
      <div className="grid gap-3 sm:grid-cols-2">
        <div>
          <Label htmlFor="event-repeat">Wiederholung</Label>
          <select
            id="event-repeat"
            value={form.repeat}
            disabled={disabled}
            onChange={(e) => {
              const repeat = e.target.value as RepeatChoice;
              onChange({
                repeat,
                weekdays:
                  repeat === "weekly" && start ? [weekdayOf(start)] : [],
              });
            }}
            className={SELECT_CLASS}
          >
            <option value="none">Nie</option>
            {(Object.keys(FREQ_LABELS) as RecurrenceFreq[]).map((f) => (
              <option key={f} value={f}>
                {FREQ_LABELS[f]}
              </option>
            ))}
          </select>
        </div>
        {form.repeat !== "none" ? (
          <div>
            <Label htmlFor="event-interval">
              {form.repeat === "daily"
                ? "Alle … Tage"
                : form.repeat === "weekly"
                  ? "Alle … Wochen"
                  : form.repeat === "monthly"
                    ? "Alle … Monate"
                    : "Alle … Jahre"}
            </Label>
            <Input
              id="event-interval"
              type="number"
              min={1}
              max={99}
              value={form.interval}
              disabled={disabled}
              onChange={(e) => onChange({ interval: e.target.value })}
            />
          </div>
        ) : null}
      </div>
      {form.repeat === "weekly" ? (
        <div>
          <Label>Wochentage</Label>
          <div
            className="mt-1.5 flex flex-wrap gap-1.5"
            role="group"
            aria-label="Wochentage"
          >
            {WEEKDAYS.map((d) => {
              const active = form.weekdays.includes(d.id);
              return (
                <button
                  key={d.id}
                  type="button"
                  disabled={disabled}
                  aria-pressed={active}
                  onClick={() =>
                    onChange({
                      weekdays: active
                        ? form.weekdays.filter((w) => w !== d.id)
                        : [...form.weekdays, d.id],
                    })
                  }
                  className={cn(
                    "h-8 w-10 rounded-md border text-xs font-medium transition-colors disabled:opacity-60",
                    active
                      ? "border-primary bg-primary text-primary-foreground"
                      : "border-border bg-background text-muted-foreground hover:bg-muted/60",
                  )}
                >
                  {d.label}
                </button>
              );
            })}
          </div>
        </div>
      ) : null}
      {form.repeat !== "none" ? (
        <div className="grid gap-3 sm:grid-cols-[auto_1fr] sm:items-end">
          <div>
            <Label htmlFor="event-end-mode">Endet</Label>
            <select
              id="event-end-mode"
              value={form.endMode}
              disabled={disabled}
              onChange={(e) => onChange({ endMode: e.target.value as EndMode })}
              className={SELECT_CLASS}
            >
              <option value="never">Nie</option>
              <option value="until">Am</option>
              <option value="count">Nach Anzahl</option>
            </select>
          </div>
          {form.endMode === "until" ? (
            <div>
              <Label htmlFor="event-until">Enddatum</Label>
              <Input
                id="event-until"
                type="date"
                value={form.until}
                disabled={disabled}
                onChange={(e) => onChange({ until: e.target.value })}
                required
              />
            </div>
          ) : form.endMode === "count" ? (
            <div>
              <Label htmlFor="event-count">Anzahl Termine</Label>
              <Input
                id="event-count"
                type="number"
                min={1}
                max={999}
                value={form.count}
                disabled={disabled}
                onChange={(e) => onChange({ count: e.target.value })}
                required
              />
            </div>
          ) : (
            <div />
          )}
        </div>
      ) : null}
      {preview ? (
        <p className="flex items-center gap-1.5 text-xs text-muted-foreground">
          <Repeat className="h-3 w-3" /> {preview}
        </p>
      ) : null}
    </div>
  );
}

export function EventDialog({
  open,
  onOpenChange,
  event,
  calendars,
  defaults,
  onCreateActivity,
}: {
  open: boolean;
  onOpenChange: (v: boolean) => void;
  /** `null` creates a new event. */
  event: CalendarEvent | null;
  calendars: CalendarListItem[];
  defaults: EventDefaults;
  /** Shown as "Aktivität erstellen" when editing an existing event (activities:manage). */
  onCreateActivity?: (event: CalendarEvent) => void;
}) {
  const queryClient = useQueryClient();
  const isEdit = event != null;
  const writable = calendars.filter((c) => c.canWrite);
  const eventCalendar = event
    ? calendars.find((c) => c.id === event.calendarId)
    : undefined;
  const readOnly = isEdit && !(eventCalendar?.canWrite ?? false);
  // Parent remounts the dialog (via `key`) on every open, so initial state is enough.
  const [form, setForm] = useState<EventFormState>(() =>
    initialFormState(event, writable, defaults),
  );
  const [scopePrompt, setScopePrompt] = useState<"save" | "delete" | null>(
    null,
  );

  function patch(update: Partial<EventFormState>) {
    setForm((prev) => ({ ...prev, ...update }));
  }

  function toggleAllDay(allDay: boolean) {
    setForm((prev) => {
      if (allDay) {
        const s = prev.start ? new Date(prev.start) : new Date();
        const e = prev.end ? new Date(prev.end) : s;
        return { ...prev, allDay, start: toDateInput(s), end: toDateInput(e) };
      }
      const s = prev.start ? new Date(`${prev.start}T09:00`) : new Date();
      const e = prev.end ? new Date(`${prev.end}T10:00`) : s;
      return {
        ...prev,
        allDay,
        start: toDateTimeInput(s),
        end: toDateTimeInput(e > s ? e : new Date(s.getTime() + 3_600_000)),
      };
    });
  }

  const formStart = form.allDay
    ? parseDateKey(form.start)
    : form.start
      ? new Date(form.start)
      : null;

  const saveMut = useMutation({
    mutationFn: async (scope: EditScope) => {
      if (!form.calendarId) throw new Error("Kalender wählen");
      const payload = buildPayload(form);
      if (isEdit && event?.isRecurring && !event.rrule) {
        // A rule the form cannot represent: leave it untouched on the server.
        payload.rrule = undefined;
      }
      if (isEdit && event) {
        return updateCalendarEvent(event.calendarId, event.uid, payload, {
          scope,
          occurrenceStart: event.recurrenceId ?? null,
        });
      }
      return createCalendarEvent(form.calendarId, payload);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: calendarKeys.all });
      onOpenChange(false);
    },
  });

  const deleteMut = useMutation({
    mutationFn: async (scope: EditScope) => {
      if (!event) throw new Error("Kein Termin gewählt");
      return deleteCalendarEvent(event.calendarId, event.uid, {
        scope,
        occurrenceStart: event.recurrenceId ?? null,
      });
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: calendarKeys.all });
      onOpenChange(false);
    },
  });

  function requestSave() {
    if (isEdit && event?.isRecurring) setScopePrompt("save");
    else saveMut.mutate("all");
  }

  function requestDelete() {
    if (!event) return;
    if (event.isRecurring) setScopePrompt("delete");
    else if (window.confirm(`Termin „${event.summary}" löschen?`))
      deleteMut.mutate("all");
  }

  const pending = saveMut.isPending || deleteMut.isPending;
  const errorMessage =
    saveMut.error instanceof Error
      ? saveMut.error.message
      : deleteMut.error instanceof Error
        ? deleteMut.error.message
        : null;
  const color = normalizeKioskCalendarColor(eventCalendar?.color);

  return (
    <>
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-lg">
          <DialogHeader>
            <DialogTitle>
              {readOnly
                ? "Termin"
                : isEdit
                  ? "Termin bearbeiten"
                  : "Termin erstellen"}
            </DialogTitle>
          </DialogHeader>
          {readOnly && eventCalendar ? (
            <p className="flex items-center gap-2 text-sm text-muted-foreground">
              <span
                className="flex h-6 w-6 items-center justify-center rounded border"
                style={{
                  borderColor: color,
                  backgroundColor: `${color}26`,
                  color,
                }}
              >
                <KioskCalendarIcon
                  icon={eventCalendar.icon}
                  className="h-3.5 w-3.5"
                />
              </span>
              {eventCalendar.name}
              {eventCalendar.kind === "ical"
                ? " · externer Kalender, nur lesbar"
                : " · nur lesbar"}
            </p>
          ) : null}
          <form
            className="space-y-4"
            onSubmit={(e) => {
              e.preventDefault();
              if (!readOnly) requestSave();
            }}
          >
            {!readOnly ? (
              <div>
                <Label htmlFor="event-calendar">Kalender *</Label>
                <select
                  id="event-calendar"
                  value={form.calendarId}
                  onChange={(e) => patch({ calendarId: e.target.value })}
                  disabled={isEdit}
                  required
                  className={SELECT_CLASS}
                >
                  {writable.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              </div>
            ) : null}
            <div>
              <Label htmlFor="event-summary">Titel *</Label>
              <Input
                id="event-summary"
                value={form.summary}
                onChange={(e) => patch({ summary: e.target.value })}
                required
                maxLength={500}
                disabled={readOnly}
              />
            </div>
            <div className="flex items-center justify-between rounded-md border border-border px-3 py-2">
              <Label htmlFor="event-all-day" className="font-normal">
                Ganztägig
              </Label>
              <Switch
                id="event-all-day"
                checked={form.allDay}
                onCheckedChange={toggleAllDay}
                disabled={readOnly}
              />
            </div>
            <div className="grid gap-4 sm:grid-cols-2">
              <div>
                <Label htmlFor="event-start">
                  {form.allDay ? "Von" : "Beginn *"}
                </Label>
                <Input
                  id="event-start"
                  type={form.allDay ? "date" : "datetime-local"}
                  value={form.start}
                  onChange={(e) => patch({ start: e.target.value })}
                  required
                  disabled={readOnly}
                />
              </div>
              <div>
                <Label htmlFor="event-end">
                  {form.allDay ? "Bis (einschließlich)" : "Ende *"}
                </Label>
                <Input
                  id="event-end"
                  type={form.allDay ? "date" : "datetime-local"}
                  value={form.end}
                  onChange={(e) => patch({ end: e.target.value })}
                  required={!form.allDay}
                  disabled={readOnly}
                />
              </div>
            </div>
            {readOnly ? (
              event?.isRecurring && event.rrule && formStart ? (
                <p className="flex items-center gap-1.5 text-xs text-muted-foreground">
                  <Repeat className="h-3 w-3" />{" "}
                  {describeRecurrence(event.rrule, formStart)}
                </p>
              ) : null
            ) : (
              <RecurrenceFields
                form={form}
                onChange={patch}
                disabled={readOnly}
                start={formStart}
              />
            )}
            {isEdit && event?.isRecurring && !event.rrule && !readOnly ? (
              <p className="text-xs text-muted-foreground">
                Die Wiederholungsregel dieser Serie kann hier nicht bearbeitet
                werden.
              </p>
            ) : null}
            <div>
              <Label htmlFor="event-location">Ort</Label>
              <Input
                id="event-location"
                value={form.location}
                onChange={(e) => patch({ location: e.target.value })}
                maxLength={500}
                disabled={readOnly}
              />
            </div>
            <div>
              <Label htmlFor="event-description">Beschreibung</Label>
              <textarea
                id="event-description"
                value={form.description}
                onChange={(e) => patch({ description: e.target.value })}
                rows={3}
                maxLength={5000}
                className={TEXTAREA_CLASS}
                disabled={readOnly}
              />
            </div>
            {errorMessage ? (
              <p className="text-sm text-destructive">{errorMessage}</p>
            ) : null}
            <div className="flex items-center justify-between gap-2">
              {isEdit && !readOnly ? (
                <Button
                  type="button"
                  variant="ghost"
                  className="text-destructive"
                  disabled={pending}
                  onClick={requestDelete}
                >
                  <Trash2 className="mr-2 h-4 w-4" />
                  Löschen
                </Button>
              ) : (
                <span />
              )}
              <div className="flex gap-2">
                {isEdit && event && onCreateActivity ? (
                  <Button
                    type="button"
                    variant="outline"
                    disabled={pending}
                    onClick={() => onCreateActivity(event)}
                  >
                    <ClipboardCheck className="mr-2 h-4 w-4" />
                    Aktivität erstellen
                  </Button>
                ) : null}
                <DialogClose asChild>
                  <Button type="button" variant="outline">
                    {readOnly ? "Schließen" : "Abbrechen"}
                  </Button>
                </DialogClose>
                {!readOnly ? (
                  <Button type="submit" disabled={pending}>
                    {saveMut.isPending ? (
                      <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                    ) : null}
                    Speichern
                  </Button>
                ) : null}
              </div>
            </div>
          </form>
        </DialogContent>
      </Dialog>
      {scopePrompt ? (
        <RecurringScopeDialog
          open
          action={scopePrompt}
          onCancel={() => setScopePrompt(null)}
          onChoose={(scope) => {
            setScopePrompt(null);
            if (scopePrompt === "delete") deleteMut.mutate(scope);
            else saveMut.mutate(scope);
          }}
        />
      ) : null}
    </>
  );
}
