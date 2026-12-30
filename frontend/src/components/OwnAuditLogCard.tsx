import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { History, Loader2 } from 'lucide-react';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { fetchMyAuditLog } from '@/lib/auth';

const PAGE_SIZE = 20;

const ownAuditLogKeys = {
  page: (offset: number) => ['me', 'audit-log', PAGE_SIZE, offset] as const,
};

function formatTimestamp(iso: string): string {
  return new Date(iso).toLocaleString('de-DE', { dateStyle: 'short', timeStyle: 'medium' });
}

/** The caller's own audit trail: what was recorded about their account, when and from where. */
export function OwnAuditLogCard() {
  const [offset, setOffset] = useState(0);
  const { data, isLoading, isError, error } = useQuery({
    queryKey: ownAuditLogKeys.page(offset),
    queryFn: () => fetchMyAuditLog(PAGE_SIZE, offset),
    staleTime: 30_000,
  });

  const total = data?.total ?? 0;

  return (
    <Card className="border-border/70 shadow-sm">
      <CardHeader className="pb-4">
        <div className="flex items-center gap-2">
          <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
            <History className="h-4 w-4" />
          </div>
          <CardTitle className="text-base">Mein Aktivitätsprotokoll</CardTitle>
        </div>
      </CardHeader>
      <CardContent className="space-y-4">
        <p className="text-sm text-muted-foreground">
          Sicherheitsrelevante Vorgänge, die zu deinem Konto protokolliert wurden (z. B.
          Anmeldungen, Änderungen, Datenexport) – mit Zeitpunkt und IP-Adresse.
        </p>
        {isLoading && <Loader2 className="h-4 w-4 animate-spin" />}
        {isError && (
          <Alert variant="destructive">
            {error instanceof Error ? error.message : 'Protokoll konnte nicht geladen werden.'}
          </Alert>
        )}
        {data && data.items.length === 0 && (
          <p className="text-sm text-muted-foreground">Keine Einträge vorhanden.</p>
        )}
        {data && data.items.length > 0 && (
          <ul className="divide-y divide-border/60 text-sm">
            {data.items.map((entry) => (
              <li key={entry.id} className="flex flex-wrap items-baseline justify-between gap-x-4 py-2">
                <span className="font-mono text-xs">
                  {entry.action}
                  {entry.resourceType ? ` · ${entry.resourceType}` : ''}
                </span>
                <span className="text-xs text-muted-foreground">
                  {formatTimestamp(entry.createdAt)}
                  {entry.ipAddress ? ` · ${entry.ipAddress}` : ''}
                </span>
              </li>
            ))}
          </ul>
        )}
        {total > PAGE_SIZE && (
          <div className="flex items-center justify-between">
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={offset === 0}
              onClick={() => setOffset(Math.max(0, offset - PAGE_SIZE))}
            >
              Neuere
            </Button>
            <span className="text-xs text-muted-foreground">
              {offset + 1}–{Math.min(offset + PAGE_SIZE, total)} von {total}
            </span>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={offset + PAGE_SIZE >= total}
              onClick={() => setOffset(offset + PAGE_SIZE)}
            >
              Ältere
            </Button>
          </div>
        )}
      </CardContent>
    </Card>
  );
}
