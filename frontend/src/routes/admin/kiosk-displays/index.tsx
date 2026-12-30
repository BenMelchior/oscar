import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import {
  createKioskDisplay,
  listKioskDisplays,
  type KioskThemeDto,
  type KioskUnitLayoutDto,
} from '@/lib/admin-api';
import { fetchUnits, type UnitItem } from '@/lib/api';
import { fetchMe } from '@/lib/auth';
import { Loader2, Monitor, Plus } from 'lucide-react';

function buildKioskUrl(displayId: string, token: string): string {
  const base = typeof window !== 'undefined' ? window.location.origin : '';
  // Fragment, not query: it is never sent to a server, so no proxy or access log sees it.
  const q = new URLSearchParams({ token });
  return `${base}/kiosk/${displayId}#${q.toString()}`;
}

function CreateKioskDialog({ onCreated }: { onCreated: (url: string) => void }) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState('');
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [shiftsBefore, setShiftsBefore] = useState(0);
  const [shiftsAfter, setShiftsAfter] = useState(2);
  const [showPositionNames, setShowPositionNames] = useState(true);
  const [showClock, setShowClock] = useState(true);
  const [title, setTitle] = useState('');
  const [refreshSec, setRefreshSec] = useState(45);
  const [theme, setTheme] = useState<KioskThemeDto>('dark');
  const queryClient = useQueryClient();

  const { data: units = [], isLoading: unitsLoading } = useQuery({
    queryKey: ['units'],
    queryFn: fetchUnits,
    enabled: open,
  });

  const { data: me } = useQuery({ queryKey: ['me'], queryFn: fetchMe, enabled: open });
  const canViewAll = me?.permissions?.includes('rosters:view_all') ?? false;
  const [showAllUnits, setShowAllUnits] = useState(false);

  const pickerUnits: UnitItem[] =
    units && canViewAll && !showAllUnits && me?.entityNames?.length
      ? units.filter((u) => u.entityName && me.entityNames.includes(u.entityName))
      : units;

  const createMut = useMutation({
    mutationFn: async () => {
      if (!name.trim()) throw new Error('Name erforderlich');
      if (selected.size === 0) throw new Error('Mindestens eine Einheit wählen');
      const unitIds = [...selected].sort((a, b) => {
        const na = units.find((u) => u.id === a)?.name ?? a;
        const nb = units.find((u) => u.id === b)?.name ?? b;
        return na.localeCompare(nb);
      });
      const unitLayouts: KioskUnitLayoutDto[] = unitIds.map((uid, i) => ({
        unitId: uid,
        sortOrder: i,
        colSpan: 6,
        shiftsBeforeCurrent: null,
        shiftsAfterCurrent: null,
      }));
      return createKioskDisplay({
        name: name.trim(),
        unitIds,
        settings: {
          shiftsBeforeCurrent: shiftsBefore,
          shiftsAfterCurrent: shiftsAfter,
          showPositionNames,
          showClock,
          title: title.trim() || null,
          refreshIntervalSeconds: refreshSec,
          theme,
          unitLayouts,
        },
      });
    },
    onSuccess: (data) => {
      queryClient.invalidateQueries({ queryKey: ['admin', 'kiosk-displays'] });
      const url = buildKioskUrl(data.id, data.plaintextToken);
      onCreated(url);
      setOpen(false);
      setName('');
      setSelected(new Set());
    },
  });

  function toggleUnit(id: string) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button>
          <Plus className="mr-2 h-4 w-4" />
          Neue Anzeige
        </Button>
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Kiosk-Anzeige erstellen</DialogTitle>
        </DialogHeader>
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            createMut.mutate();
          }}
        >
          <div>
            <Label htmlFor="kd-name">Name *</Label>
            <Input id="kd-name" value={name} onChange={(e) => setName(e.target.value)} required />
          </div>
          <div>
            <Label htmlFor="kd-title">Titel auf dem Bildschirm (optional)</Label>
            <Input id="kd-title" value={title} onChange={(e) => setTitle(e.target.value)} placeholder="Leer = Anzeigename" />
          </div>
          <div>
            <Label>Design</Label>
            <div className="mt-2 inline-flex rounded-lg border border-border p-1">
              <Button
                type="button"
                variant={theme === 'light' ? 'default' : 'ghost'}
                size="sm"
                onClick={() => setTheme('light')}
              >
                Hell
              </Button>
              <Button
                type="button"
                variant={theme === 'dark' ? 'default' : 'ghost'}
                size="sm"
                onClick={() => setTheme('dark')}
              >
                Dunkel
              </Button>
              <Button
                type="button"
                variant={theme === 'system' ? 'default' : 'ghost'}
                size="sm"
                onClick={() => setTheme('system')}
              >
                System
              </Button>
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <Label htmlFor="kd-before">Schichten vor „jetzt“</Label>
              <Input
                id="kd-before"
                type="number"
                min={0}
                max={20}
                value={shiftsBefore}
                onChange={(e) => setShiftsBefore(Number(e.target.value) || 0)}
              />
            </div>
            <div>
              <Label htmlFor="kd-after">Schichten nach „jetzt“</Label>
              <Input
                id="kd-after"
                type="number"
                min={0}
                max={20}
                value={shiftsAfter}
                onChange={(e) => setShiftsAfter(Number(e.target.value) || 0)}
              />
            </div>
          </div>
          <div>
            <Label htmlFor="kd-refresh">Aktualisierung (Sekunden, 15–120)</Label>
            <Input
              id="kd-refresh"
              type="number"
              min={15}
              max={120}
              value={refreshSec}
              onChange={(e) => setRefreshSec(Number(e.target.value) || 45)}
            />
          </div>
          <div className="flex items-center justify-between gap-4">
            <Label htmlFor="kd-pos">Positionsnamen anzeigen</Label>
            <Switch id="kd-pos" checked={showPositionNames} onCheckedChange={setShowPositionNames} />
          </div>
          <div className="flex items-center justify-between gap-4">
            <Label htmlFor="kd-clock">Uhrzeit anzeigen</Label>
            <Switch id="kd-clock" checked={showClock} onCheckedChange={setShowClock} />
          </div>
          <div>
            <Label>Einheiten *</Label>
            {canViewAll ? (
              <div className="mt-2 mb-2 flex items-center gap-2">
                <Switch id="kd-show-all" checked={showAllUnits} onCheckedChange={setShowAllUnits} />
                <Label htmlFor="kd-show-all" className="cursor-pointer text-sm font-normal">
                  Alle Fahrzeuge anzeigen
                </Label>
              </div>
            ) : null}
            <div className="mt-1 max-h-48 overflow-y-auto rounded-md border border-border p-2 text-sm">
              {unitsLoading ? (
                <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
              ) : (
                pickerUnits.map((u) => (
                  <label key={u.id} className="flex cursor-pointer items-center gap-2 py-1">
                    <input
                      type="checkbox"
                      checked={selected.has(u.id)}
                      onChange={() => toggleUnit(u.id)}
                    />
                    <span>
                      {u.name}
                      {showAllUnits && u.entityName ? (
                        <span className="ml-1 text-muted-foreground">({u.entityName})</span>
                      ) : null}
                    </span>
                  </label>
                ))
              )}
            </div>
          </div>
          {createMut.isError ? (
            <p className="text-sm text-destructive">
              {createMut.error instanceof Error ? createMut.error.message : 'Fehler'}
            </p>
          ) : null}
          <div className="flex justify-end gap-2">
            <DialogClose asChild>
              <Button type="button" variant="outline">
                Abbrechen
              </Button>
            </DialogClose>
            <Button type="submit" disabled={createMut.isPending}>
              {createMut.isPending && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
              Erstellen
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function AdminKioskDisplaysPage() {
  const [lastUrl, setLastUrl] = useState<string | null>(null);

  const { data, isLoading, error } = useQuery({
    queryKey: ['admin', 'kiosk-displays'],
    queryFn: listKioskDisplays,
  });

  async function copyUrl(url: string) {
    try {
      await navigator.clipboard.writeText(url);
      setLastUrl(url);
    } catch {
      setLastUrl(url);
    }
  }

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Kiosk-Anzeigen"
          action={<CreateKioskDialog onCreated={(url) => void copyUrl(url)} />}
        />
        {lastUrl ? (
          <p className="text-sm text-muted-foreground">
            URL in Zwischenablage kopiert.{' '}
            <a className="text-primary underline" href={lastUrl} target="_blank" rel="noreferrer">
              Öffnen
            </a>
          </p>
        ) : null}
        {isLoading ? (
          <div className="flex items-center gap-2 text-muted-foreground">
            <Loader2 className="h-5 w-5 animate-spin" />
            Laden …
          </div>
        ) : error ? (
          <p className="text-destructive">{error instanceof Error ? error.message : 'Fehler'}</p>
        ) : (
          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            {(data ?? []).map((d) => (
              <Card key={d.id}>
                <CardContent className="flex flex-col gap-2 p-4">
                  <div className="flex items-start gap-2">
                    <Monitor className="mt-0.5 h-5 w-5 shrink-0 text-primary" />
                    <div className="min-w-0">
                      <Link to="/admin/kiosk-displays/$id" params={{ id: d.id }} className="font-semibold hover:underline">
                        {d.name}
                      </Link>
                      <p className="text-xs text-muted-foreground">
                        {d.unitIds.length} Einheit(en) · alle {d.settings.refreshIntervalSeconds}s
                      </p>
                      <p className="text-xs text-muted-foreground">
                        {d.lastUsedAt
                          ? `Zuletzt aktiv ${new Date(d.lastUsedAt).toLocaleString('de-CH')}`
                          : 'Noch nie aufgerufen'}
                        {d.tokenExpiresAt
                          ? ` · Link gültig bis ${new Date(d.tokenExpiresAt).toLocaleDateString('de-CH')}`
                          : ''}
                      </p>
                    </div>
                  </div>
                  <Button variant="outline" size="sm" asChild>
                    <Link to="/admin/kiosk-displays/$id" params={{ id: d.id }}>
                      Bearbeiten
                    </Link>
                  </Button>
                </CardContent>
              </Card>
            ))}
          </div>
        )}
      </div>
    </AppLayout>
  );
}
