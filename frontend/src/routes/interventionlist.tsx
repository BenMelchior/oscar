import { useEffect, useMemo, useRef, useState } from 'react';
import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { Card, CardContent } from '@/components/ui/card';
import { fetchInterventions } from '@/lib/api';
import { fetchMe } from '@/lib/auth';
import { canOpenIntervention, canViewAlarms } from '@/lib/alarm-permissions';
import { triggerDemoAlarm, useInstance } from '@/lib/instance';
import { Button } from '@/components/ui/button';
import { BellRing, Loader2 } from 'lucide-react';

/** Demo instances only: fires a synthetic alarm and reports the outcome in a short notice. */
function DemoAlarmButton() {
  const queryClient = useQueryClient();
  const [notice, setNotice] = useState<{ text: string; error: boolean } | null>(null);
  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 4000);
    return () => window.clearTimeout(timer);
  }, [notice]);
  const mutation = useMutation({
    mutationFn: triggerDemoAlarm,
    onSuccess: (result) => {
      setNotice({ text: `Demo-Alarm ausgelöst: ${result.keyword}`, error: false });
      void queryClient.invalidateQueries({ queryKey: ['interventions'] });
    },
    onError: (error) => {
      setNotice({
        text: error instanceof Error ? error.message : 'Demo-Alarm fehlgeschlagen',
        error: true,
      });
    },
  });
  return (
    <>
      <Button onClick={() => mutation.mutate()} disabled={mutation.isPending}>
        {mutation.isPending ? (
          <Loader2 className="h-4 w-4 animate-spin" />
        ) : (
          <BellRing className="h-4 w-4" />
        )}
        Demo-Alarm auslösen
      </Button>
      {notice ? (
        <div
          role="status"
          className={`fixed bottom-6 left-1/2 z-50 -translate-x-1/2 rounded-xl border px-4 py-3 text-sm shadow-lg ${
            notice.error
              ? 'border-destructive/50 bg-card text-destructive'
              : 'border-border bg-card text-foreground'
          }`}
        >
          {notice.text}
        </div>
      ) : null}
    </>
  );
}

export function InterventionListPage() {
  const PAGE_SIZE = 25;
  const { data: user } = useQuery({ queryKey: ['me'], queryFn: fetchMe });
  const canViewList = !!user && canViewAlarms(user.permissions);
  const isDemo = !!useInstance().data?.demo;
  const sentinelRef = useRef<HTMLDivElement | null>(null);

  const {
    data,
    isLoading,
    isFetching,
    error,
    hasNextPage,
    fetchNextPage,
    isFetchingNextPage,
  } = useInfiniteQuery({
    queryKey: ['interventions'],
    enabled: canViewList,
    initialPageParam: 0,
    queryFn: ({ pageParam }) =>
      fetchInterventions({ limit: PAGE_SIZE, offset: pageParam as number }),
    getNextPageParam: (lastPage, allPages) => {
      const loaded = allPages.reduce((sum, p) => sum + p.interventions.length, 0);
      return loaded < lastPage.total ? loaded : undefined;
    },
  });

  const interventions = data?.pages.flatMap((p) => p.interventions) ?? [];
  const total = data?.pages[0]?.total ?? interventions.length;

  useEffect(() => {
    const node = sentinelRef.current;
    if (!node) return;
    const observer = new IntersectionObserver(
      (entries) => {
        const entry = entries[0];
        if (entry?.isIntersecting && hasNextPage && !isFetchingNextPage) {
          void fetchNextPage();
        }
      },
      { rootMargin: '400px 0px' }
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [hasNextPage, isFetchingNextPage, fetchNextPage]);
  const sortedInterventions = useMemo(() => {
    const toMillis = (value: string | null) => {
      if (!value) return Number.NEGATIVE_INFINITY;
      const millis = new Date(value).getTime();
      return Number.isNaN(millis) ? Number.NEGATIVE_INFINITY : millis;
    };
    return [...interventions].sort(
      (a, b) => toMillis(b.alarmDatetime) - toMillis(a.alarmDatetime)
    );
  }, [interventions]);
  const groups = useMemo(() => {
    const grouped = new Map<string, typeof sortedInterventions>();
    for (const intervention of sortedInterventions) {
      let key = 'unknown';
      if (intervention.alarmDatetime) {
        const date = new Date(intervention.alarmDatetime);
        // Use local date components to avoid UTC conversion issues
        const year = date.getFullYear();
        const month = String(date.getMonth() + 1).padStart(2, '0');
        const day = String(date.getDate()).padStart(2, '0');
        key = `${year}-${month}-${day}`;
      }
      if (!grouped.has(key)) grouped.set(key, []);
      grouped.get(key)!.push(intervention);
    }

    return Array.from(grouped.entries()).map(([dateKey, items]) => ({
      dateKey,
      items,
    }));
  }, [sortedInterventions]);

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader
          title="Einsätze"
          action={isDemo && canViewList ? <DemoAlarmButton /> : undefined}
        />

        {!!user && !canViewList && (
          <Card className="border-destructive/50">
            <CardContent className="py-6 text-sm text-destructive">
              Keine Berechtigung für Einsätze
            </CardContent>
          </Card>
        )}

        {(!user || isLoading) && (
          <div className="flex items-center justify-center gap-2 py-12">
            <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
            <span className="text-sm text-muted-foreground">Einsätze werden geladen...</span>
          </div>
        )}

        {error && (
          <Card className="border-destructive/50">
            <CardContent className="py-6 text-sm text-destructive">
              {(error as Error).message}
            </CardContent>
          </Card>
        )}

        {canViewList && !isLoading && !error && interventions.length === 0 && (
          <Card className="border-dashed">
            <CardContent className="py-12 text-center text-muted-foreground">
              Keine Einsätze gefunden.
            </CardContent>
          </Card>
        )}

        {canViewList &&
          !isLoading &&
          !error &&
          groups.map((group, index) => {
            const heading =
              group.dateKey === 'unknown'
                ? 'Ohne Datum'
                : new Intl.DateTimeFormat('de-DE', {
                    weekday: 'long',
                    day: '2-digit',
                    month: '2-digit',
                    year: 'numeric',
                  }).format(new Date(`${group.dateKey}T00:00:00Z`));
            return (
              <div key={group.dateKey} className="space-y-3">
                <div
                  className={`text-sm font-semibold capitalize text-foreground/90 ${index > 0 ? 'mt-8 border-t border-border pt-6' : ''}`}
                >
                  {heading}
                </div>
                <Card className="overflow-hidden">
                  <CardContent className="p-0">
                    <div className="px-4 py-2 text-xs text-muted-foreground sm:hidden">
                      Horizontal wischen für weitere Spalten
                    </div>
                    <div className="overflow-x-auto">
                      <table className="w-full min-w-[760px] text-sm">
                        <thead>
                          <tr className="border-b border-border bg-muted/40">
                            <th className="px-5 py-3 text-left font-medium">Uhrzeit</th>
                            <th className="px-5 py-3 text-left font-medium">Stichwort</th>
                            <th className="px-5 py-3 text-left font-medium">Ortschaft</th>
                            <th className="px-5 py-3 text-left font-medium">
                              Alarmiertes Einsatzmittel
                            </th>
                          </tr>
                        </thead>
                        <tbody>
                          {group.items.map((intervention) => {
                            const alarmDate = intervention.alarmDatetime
                              ? new Date(intervention.alarmDatetime)
                              : null;
                            const time = alarmDate
                              ? new Intl.DateTimeFormat('de-DE', { timeStyle: 'short' }).format(alarmDate)
                              : '—';
                            return (
                              <tr
                                key={intervention.id}
                                className="border-b border-border last:border-0 hover:bg-muted/30 transition-colors"
                              >
                                <td className="px-5 py-3.5">{time}</td>
                                <td className="px-5 py-3.5">
                                  {canOpenIntervention(user?.permissions, intervention) ? (
                                    <Link
                                      to="/interventionlist/$alarmId"
                                      params={{ alarmId: intervention.id }}
                                      className="font-medium text-primary hover:underline"
                                    >
                                      {intervention.keyword ?? '—'}
                                    </Link>
                                  ) : (
                                    <span className="font-medium">
                                      {intervention.keyword ?? '—'}
                                    </span>
                                  )}
                                </td>
                                <td className="px-5 py-3.5">{intervention.targetLocality ?? '—'}</td>
                                <td className="px-5 py-3.5">{intervention.resourceCalled ?? '—'}</td>
                              </tr>
                            );
                          })}
                        </tbody>
                      </table>
                    </div>
                  </CardContent>
                </Card>
              </div>
            );
          })}

        {canViewList && !isLoading && !error && (
          <p className="text-sm text-muted-foreground">
            {total} Einsätze
            {isFetchingNextPage ? ' (lade mehr...)' : isFetching ? ' (aktualisiere...)' : ''}
          </p>
        )}
        <div ref={sentinelRef} aria-hidden className="h-1 w-full" />
      </div>
    </AppLayout>
  );
}
