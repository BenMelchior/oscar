import {
  Fragment,
  useEffect,
  useRef,
  useState,
  type ComponentProps,
  type ReactNode,
} from 'react';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useNavigate, useSearch } from '@tanstack/react-router';
import {
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Download,
  Filter,
  Loader2,
  Search,
  X,
} from 'lucide-react';

import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { Alert } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import {
  exportAuditLogsCsv,
  fetchAuditLogFacets,
  fetchAuditLogs,
  type AuditLogListItem,
} from '@/lib/admin-api';
import {
  activeAuditFilterCount,
  AUDIT_DEFAULT_PAGE_SIZE,
  AUDIT_PAGE_SIZES,
  auditSearchToQuery,
  toDateKey,
  type AuditSearch,
} from '@/lib/audit-search';
import { cn } from '@/lib/utils';

const auditQueryKeys = {
  all: ['admin', 'audit'] as const,
  list: (search: AuditSearch) => [...auditQueryKeys.all, 'list', search] as const,
  facets: () => [...auditQueryKeys.all, 'facets'] as const,
};

const SELECT_CLASS =
  'mt-1 h-10 w-full rounded-xl border border-input bg-background px-3 text-sm text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background';

const DATE_PRESETS: { label: string; days: number }[] = [
  { label: 'Heute', days: 0 },
  { label: '7 Tage', days: 6 },
  { label: '30 Tage', days: 29 },
];

const dateTimeFormat = new Intl.DateTimeFormat('de-DE', { dateStyle: 'short', timeStyle: 'medium' });

export function AdminAuditPage() {
  const search: AuditSearch = useSearch({ from: '/admin/audit' });
  const navigate = useNavigate({ from: '/admin/audit' });
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const [exporting, setExporting] = useState(false);
  const [exportMessage, setExportMessage] = useState<{ kind: 'error' | 'info'; text: string } | null>(
    null
  );

  const pageSize = search.pageSize ?? AUDIT_DEFAULT_PAGE_SIZE;
  const page = search.page ?? 1;

  const { data, isLoading, isFetching, error } = useQuery({
    queryKey: auditQueryKeys.list(search),
    queryFn: () => fetchAuditLogs(auditSearchToQuery(search)),
    placeholderData: keepPreviousData,
    staleTime: 15_000,
  });
  const { data: facets } = useQuery({
    queryKey: auditQueryKeys.facets(),
    queryFn: fetchAuditLogFacets,
    staleTime: 60_000,
  });

  /** Changes filters and goes back to page 1; `undefined` clears a filter. */
  const setFilters = (patch: Partial<AuditSearch>) => {
    void navigate({
      search: (prev: AuditSearch) => ({ ...prev, ...patch, page: undefined }),
      replace: true,
    });
  };
  const setPage = (next: number) => {
    void navigate({
      search: (prev: AuditSearch) => ({ ...prev, page: next > 1 ? next : undefined }),
    });
  };
  const resetFilters = () => {
    void navigate({ search: { pageSize: search.pageSize }, replace: true });
  };

  const applyPreset = (days: number) => {
    const to = new Date();
    const from = new Date();
    from.setDate(to.getDate() - days);
    setFilters({ from: toDateKey(from), to: toDateKey(to) });
  };

  const toggleExpanded = (id: string) => {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const handleExport = async () => {
    setExportMessage(null);
    setExporting(true);
    try {
      const { blob, filename, truncated } = await exportAuditLogsCsv(auditSearchToQuery(search, false));
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = filename;
      document.body.appendChild(link);
      link.click();
      link.remove();
      URL.revokeObjectURL(url);
      if (truncated) {
        setExportMessage({
          kind: 'info',
          text: 'Export auf die neuesten 50.000 Einträge begrenzt. Für ältere Einträge den Zeitraum einschränken.',
        });
      }
    } catch (err) {
      setExportMessage({
        kind: 'error',
        text: err instanceof Error ? err.message : 'Export fehlgeschlagen.',
      });
    } finally {
      setExporting(false);
    }
  };

  const activeCount = activeAuditFilterCount(search);
  const total = data?.total ?? 0;
  const pageCount = Math.max(1, Math.ceil(total / pageSize));
  const firstRow = total === 0 ? 0 : (page - 1) * pageSize + 1;
  const lastRow = Math.min(total, page * pageSize);
  const items = data?.items ?? [];

  // An action/resource type from the URL that is not (or no longer) in the facets still needs an
  // option, or the select would silently show "Alle".
  const actionOptions = withCurrent(facets?.actions ?? [], search.action);
  const resourceTypeOptions = withCurrent(facets?.resourceTypes ?? [], search.resourceType);

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Audit-Protokoll"
          action={
            <Button onClick={handleExport} disabled={exporting || total === 0}>
              {exporting ? (
                <Loader2 className="mr-2 h-4 w-4 animate-spin" />
              ) : (
                <Download className="mr-2 h-4 w-4" />
              )}
              CSV exportieren
            </Button>
          }
        />

        <Card>
          <CardContent className="space-y-4 p-5">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2 text-sm font-medium">
                <Filter className="h-4 w-4 text-muted-foreground" />
                Filter
                {activeCount > 0 && <Badge variant="secondary">{activeCount} aktiv</Badge>}
              </div>
              {activeCount > 0 && (
                <Button variant="ghost" size="sm" onClick={resetFilters}>
                  <X className="mr-1 h-4 w-4" />
                  Zurücksetzen
                </Button>
              )}
            </div>

            <div>
              <Label htmlFor="audit-search">Suche</Label>
              <div className="relative mt-1">
                <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
                <DebouncedInput
                  id="audit-search"
                  className="pl-9"
                  value={search.q ?? ''}
                  onCommit={(q) => setFilters({ q: q || undefined })}
                  placeholder="Aktion, Benutzer, Ressource, IP oder Details"
                />
              </div>
            </div>

            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
              <Field label="Benutzer" htmlFor="audit-user">
                <select
                  id="audit-user"
                  className={SELECT_CLASS}
                  value={search.user ?? ''}
                  onChange={(e) => setFilters({ user: e.target.value || undefined })}
                >
                  <option value="">Alle Benutzer</option>
                  <option value="system">System ({facets?.systemCount ?? 0})</option>
                  {(facets?.users ?? []).map((u) => (
                    <option key={u.id} value={u.id}>
                      {(u.displayName ?? u.handle ?? u.id) + (u.handle ? ` · ${u.handle}` : '')} (
                      {u.count})
                    </option>
                  ))}
                </select>
              </Field>
              <Field label="Aktion" htmlFor="audit-action">
                <select
                  id="audit-action"
                  className={SELECT_CLASS}
                  value={search.action ?? ''}
                  onChange={(e) => setFilters({ action: e.target.value || undefined })}
                >
                  <option value="">Alle Aktionen</option>
                  {actionOptions.map((a) => (
                    <option key={a.value} value={a.value}>
                      {a.value}
                      {a.count !== null ? ` (${a.count})` : ''}
                    </option>
                  ))}
                </select>
              </Field>
              <Field label="Ressourcentyp" htmlFor="audit-resource-type">
                <select
                  id="audit-resource-type"
                  className={SELECT_CLASS}
                  value={search.resourceType ?? ''}
                  onChange={(e) => setFilters({ resourceType: e.target.value || undefined })}
                >
                  <option value="">Alle Typen</option>
                  {resourceTypeOptions.map((r) => (
                    <option key={r.value} value={r.value}>
                      {r.value}
                      {r.count !== null ? ` (${r.count})` : ''}
                    </option>
                  ))}
                </select>
              </Field>
              <Field label="Ressourcen-ID" htmlFor="audit-resource-id">
                <DebouncedInput
                  id="audit-resource-id"
                  className="mt-1 font-mono text-xs"
                  value={search.resourceId ?? ''}
                  onCommit={(id) => setFilters({ resourceId: id || undefined })}
                  placeholder="UUID"
                />
              </Field>
              <Field label="IP-Adresse" htmlFor="audit-ip">
                <DebouncedInput
                  id="audit-ip"
                  className="mt-1"
                  value={search.ip ?? ''}
                  onCommit={(ip) => setFilters({ ip: ip || undefined })}
                  placeholder="z. B. 192.168."
                />
              </Field>
              <Field label="Von" htmlFor="audit-from">
                <Input
                  id="audit-from"
                  type="date"
                  className="mt-1"
                  value={search.from ?? ''}
                  max={search.to}
                  onChange={(e) => setFilters({ from: e.target.value || undefined })}
                />
              </Field>
              <Field label="Bis" htmlFor="audit-to">
                <Input
                  id="audit-to"
                  type="date"
                  className="mt-1"
                  value={search.to ?? ''}
                  min={search.from}
                  onChange={(e) => setFilters({ to: e.target.value || undefined })}
                />
              </Field>
              <div>
                <span className="text-sm font-medium">Zeitraum</span>
                <div className="mt-1 flex flex-wrap gap-2">
                  {DATE_PRESETS.map((p) => (
                    <Button
                      key={p.label}
                      type="button"
                      variant="outline"
                      size="sm"
                      onClick={() => applyPreset(p.days)}
                    >
                      {p.label}
                    </Button>
                  ))}
                </div>
              </div>
            </div>
          </CardContent>
        </Card>

        {exportMessage && (
          <Alert variant={exportMessage.kind === 'error' ? 'destructive' : 'default'}>
            {exportMessage.text}
          </Alert>
        )}
        {error && (
          <Alert variant="destructive">
            {error instanceof Error ? error.message : 'Audit-Einträge konnten nicht geladen werden.'}
          </Alert>
        )}

        <Card className="overflow-hidden">
          <CardContent className="p-0">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 text-sm">
              <span className="flex items-center gap-2 text-muted-foreground">
                {total === 0 ? 'Keine Einträge' : `${firstRow}–${lastRow} von ${total} Einträgen`}
                {isFetching && !isLoading && <Loader2 className="h-4 w-4 animate-spin" />}
              </span>
              <label className="flex items-center gap-2 text-muted-foreground">
                Pro Seite
                <select
                  className="h-8 rounded-lg border border-input bg-background px-2 text-sm text-foreground"
                  value={pageSize}
                  onChange={(e) =>
                    setFilters({
                      pageSize:
                        Number(e.target.value) === AUDIT_DEFAULT_PAGE_SIZE
                          ? undefined
                          : Number(e.target.value),
                    })
                  }
                >
                  {AUDIT_PAGE_SIZES.map((size) => (
                    <option key={size} value={size}>
                      {size}
                    </option>
                  ))}
                </select>
              </label>
            </div>

            {isLoading ? (
              <div className="flex items-center justify-center gap-2 py-12">
                <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
                <span className="text-sm text-muted-foreground">Audit-Einträge werden geladen...</span>
              </div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full min-w-[900px] text-sm">
                  <thead>
                    <tr className="border-b border-border bg-muted/40">
                      <th className="w-10 px-2 py-3" aria-label="Details" />
                      <th className="px-4 py-3 text-left font-medium">Zeitpunkt</th>
                      <th className="px-4 py-3 text-left font-medium">Benutzer</th>
                      <th className="px-4 py-3 text-left font-medium">Aktion</th>
                      <th className="px-4 py-3 text-left font-medium">Ressource</th>
                      <th className="px-4 py-3 text-left font-medium">IP</th>
                    </tr>
                  </thead>
                  <tbody>
                    {items.map((item) => (
                      <AuditRow
                        key={item.id}
                        item={item}
                        expanded={expanded.has(item.id)}
                        onToggle={() => toggleExpanded(item.id)}
                        onFilter={setFilters}
                      />
                    ))}
                    {items.length === 0 && (
                      <tr>
                        <td colSpan={6} className="px-4 py-10 text-center text-muted-foreground">
                          Keine Audit-Einträge gefunden.
                        </td>
                      </tr>
                    )}
                  </tbody>
                </table>
              </div>
            )}

            {pageCount > 1 && (
              <div className="flex items-center justify-between gap-2 border-t border-border px-4 py-3">
                <Button
                  variant="outline"
                  size="sm"
                  disabled={page <= 1}
                  onClick={() => setPage(page - 1)}
                >
                  <ChevronLeft className="mr-1 h-4 w-4" />
                  Zurück
                </Button>
                <span className="text-sm text-muted-foreground">
                  Seite {page} von {pageCount}
                </span>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={page >= pageCount}
                  onClick={() => setPage(page + 1)}
                >
                  Weiter
                  <ChevronRight className="ml-1 h-4 w-4" />
                </Button>
              </div>
            )}
          </CardContent>
        </Card>
      </div>
    </AppLayout>
  );
}

function AuditRow({
  item,
  expanded,
  onToggle,
  onFilter,
}: {
  item: AuditLogListItem;
  expanded: boolean;
  onToggle: () => void;
  onFilter: (patch: Partial<AuditSearch>) => void;
}) {
  const hasDetails = item.details !== null && Object.keys(item.details).length > 0;
  const filterButton = 'text-left hover:underline focus-visible:outline-none focus-visible:underline';
  return (
    <Fragment>
      <tr className={cn('border-b border-border', expanded && 'border-b-0 bg-muted/20')}>
        <td className="px-2 py-3 align-top">
          {hasDetails && (
            <button
              type="button"
              onClick={onToggle}
              aria-expanded={expanded}
              aria-label={expanded ? 'Details ausblenden' : 'Details anzeigen'}
              className="rounded p-1 text-muted-foreground hover:bg-muted hover:text-foreground"
            >
              <ChevronDown className={cn('h-4 w-4 transition-transform', !expanded && '-rotate-90')} />
            </button>
          )}
        </td>
        <td className="whitespace-nowrap px-4 py-3 align-top tabular-nums">
          {dateTimeFormat.format(new Date(item.createdAt))}
        </td>
        <td className="px-4 py-3 align-top">
          {item.userId ? (
            <button
              type="button"
              className={filterButton}
              title="Nach diesem Benutzer filtern"
              onClick={() => onFilter({ user: item.userId ?? undefined })}
            >
              <div>{item.userDisplayName ?? item.userHandle ?? 'Unbekannt'}</div>
              {item.userHandle && (
                <div className="text-xs text-muted-foreground">{item.userHandle}</div>
              )}
            </button>
          ) : (
            <button
              type="button"
              className={cn(filterButton, 'text-muted-foreground')}
              title="Nur System-Einträge"
              onClick={() => onFilter({ user: 'system' })}
            >
              System
            </button>
          )}
        </td>
        <td className="px-4 py-3 align-top">
          <button
            type="button"
            title="Nach dieser Aktion filtern"
            onClick={() => onFilter({ action: item.action })}
          >
            <Badge variant="secondary" className="cursor-pointer hover:bg-info/25">
              {item.action}
            </Badge>
          </button>
        </td>
        <td className="px-4 py-3 align-top">
          {item.resourceType ? (
            <div>
              <button
                type="button"
                className={filterButton}
                title="Nach diesem Ressourcentyp filtern"
                onClick={() => onFilter({ resourceType: item.resourceType ?? undefined })}
              >
                {item.resourceType}
              </button>
              {item.resourceId && (
                <button
                  type="button"
                  className={cn(filterButton, 'block font-mono text-xs text-muted-foreground')}
                  title="Nach dieser Ressource filtern"
                  onClick={() => onFilter({ resourceId: item.resourceId ?? undefined })}
                >
                  {item.resourceId}
                </button>
              )}
            </div>
          ) : (
            '—'
          )}
        </td>
        <td className="px-4 py-3 align-top">
          {item.ipAddress ? (
            <button
              type="button"
              className={cn(filterButton, 'font-mono text-xs')}
              title="Nach dieser IP filtern"
              onClick={() => onFilter({ ip: item.ipAddress ?? undefined })}
            >
              {item.ipAddress}
            </button>
          ) : (
            '—'
          )}
        </td>
      </tr>
      {expanded && hasDetails && (
        <tr className="border-b border-border bg-muted/20">
          <td />
          <td colSpan={5} className="px-4 pb-4">
            <pre className="max-h-80 overflow-auto rounded-lg border border-border bg-background p-3 font-mono text-xs">
              {JSON.stringify(item.details, null, 2)}
            </pre>
          </td>
        </tr>
      )}
    </Fragment>
  );
}

function Field({ label, htmlFor, children }: { label: string; htmlFor: string; children: ReactNode }) {
  return (
    <div>
      <Label htmlFor={htmlFor}>{label}</Label>
      {children}
    </div>
  );
}

/**
 * Text input that keeps its own draft and commits after a short pause, so typing does not
 * navigate on every keystroke. Adopts outside changes (e.g. "Zurücksetzen") during render.
 */
function DebouncedInput({
  value,
  onCommit,
  ...props
}: { value: string; onCommit: (value: string) => void } & Omit<
  ComponentProps<typeof Input>,
  'value' | 'onChange'
>) {
  const [draft, setDraft] = useState(value);
  const [lastCommitted, setLastCommitted] = useState(value);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  if (value !== lastCommitted) {
    setLastCommitted(value);
    setDraft(value);
  }

  useEffect(
    () => () => {
      if (timer.current) clearTimeout(timer.current);
    },
    []
  );

  const commit = (next: string) => {
    if (timer.current) clearTimeout(timer.current);
    const trimmed = next.trim();
    if (trimmed === lastCommitted) return;
    setLastCommitted(trimmed);
    onCommit(trimmed);
  };

  return (
    <Input
      {...props}
      value={draft}
      onChange={(e) => {
        const next = e.target.value;
        setDraft(next);
        if (timer.current) clearTimeout(timer.current);
        timer.current = setTimeout(() => commit(next), 400);
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter') commit(draft);
      }}
      onBlur={() => commit(draft)}
    />
  );
}

function withCurrent(
  options: { value: string; count: number }[],
  current: string | undefined
): { value: string; count: number | null }[] {
  if (!current || options.some((o) => o.value === current)) return options;
  return [{ value: current, count: null }, ...options];
}
