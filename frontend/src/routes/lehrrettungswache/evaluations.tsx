import { useMemo, useState } from 'react';
import { useNavigate, useSearch } from '@tanstack/react-router';
import { useInfiniteQuery, useQuery, type InfiniteData } from '@tanstack/react-query';
import { AppLayout } from '@/components/AppLayout';
import { ManualEvaluationDialog } from '@/components/internship/ManualEvaluationDialog';
import { PageHeader } from '@/components/PageHeader';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { fetchMe } from '@/lib/auth';
import { fetchInternshipRequestsPage, type InternshipRequestListPage } from '@/lib/api';
import {
  INTERNSHIP_PRECEPTOR_PERMISSION,
  INTERNSHIP_SHIFT_COMPANION_PERMISSION,
  INTERNSHIP_REQUESTS_READ_ALL_PERMISSION,
} from '@/lib/route-guards';
import { InternshipRequestListSections } from '@/routes/internship/request-list-sections';
import { Loader2 } from 'lucide-react';

type RequestStatusFilter = 'all' | 'pending' | 'completed' | 'rejected';

const EVALUATION_WINDOW_DAYS = 7;
const EVALUATION_LOAD_MORE_COUNT = 25;

type EvaluationPageParam = { kind: 'initial' } | { kind: 'cursor'; before: string };

function subDays(date: Date, days: number): Date {
  const next = new Date(date);
  next.setDate(next.getDate() - days);
  return next;
}

function parseStatusFilter(value: unknown): RequestStatusFilter {
  if (value === 'pending' || value === 'completed' || value === 'rejected') {
    return value;
  }
  return 'all';
}

export function TrainingEvaluationsPage() {
  const navigate = useNavigate();
  const [manualOpen, setManualOpen] = useState(false);
  const search = useSearch({ strict: false }) as {
    internshipId?: string;
    preceptorId?: string;
    status?: string;
  };

  const statusFilter = parseStatusFilter(search.status);
  const internshipFilter = search.internshipId?.trim() ?? '';
  const preceptorFilter = search.preceptorId?.trim() ?? '';

  const { data: user, isLoading: userLoading } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
  });

  const canViewTrainingEvaluations =
    (user?.permissions?.includes(INTERNSHIP_PRECEPTOR_PERMISSION) ||
      user?.permissions?.includes(INTERNSHIP_SHIFT_COMPANION_PERMISSION) ||
      user?.permissions?.includes(INTERNSHIP_REQUESTS_READ_ALL_PERMISSION)) ??
    false;
  const canCreateManualEvaluation =
    (user?.permissions?.includes(INTERNSHIP_PRECEPTOR_PERMISSION) ||
      user?.permissions?.includes(INTERNSHIP_SHIFT_COMPANION_PERMISSION)) ??
    false;
  const showHandlerColumn =
    (user?.permissions?.includes(INTERNSHIP_PRECEPTOR_PERMISSION) ||
      user?.permissions?.includes(INTERNSHIP_REQUESTS_READ_ALL_PERMISSION)) ??
    false;

  const {
    data: requestPages,
    isLoading: requestsLoading,
    isFetchingNextPage,
    fetchNextPage,
    hasNextPage,
  } = useInfiniteQuery<
    InternshipRequestListPage,
    Error,
    InfiniteData<InternshipRequestListPage>,
    string[],
    EvaluationPageParam
  >({
    queryKey: ['internship-requests', 'training', 'paged'],
    queryFn: async ({ pageParam }) => {
      if (pageParam.kind === 'initial') {
        return fetchInternshipRequestsPage('training', {
          createdAfter: subDays(new Date(), EVALUATION_WINDOW_DAYS).toISOString(),
        });
      }
      return fetchInternshipRequestsPage('training', {
        before: pageParam.before,
        limit: EVALUATION_LOAD_MORE_COUNT,
      });
    },
    initialPageParam: { kind: 'initial' },
    getNextPageParam: (lastPage, allPages): EvaluationPageParam | undefined => {
      if (!lastPage.hasMore) return undefined;

      const loadedItems = allPages.flatMap((page) => page.items);
      const before =
        loadedItems.length > 0
          ? loadedItems.reduce((oldest, request) =>
              request.createdAt < oldest ? request.createdAt : oldest
            , loadedItems[0].createdAt)
          : subDays(new Date(), EVALUATION_WINDOW_DAYS).toISOString();

      return { kind: 'cursor', before };
    },
    enabled: canViewTrainingEvaluations,
  });

  const evaluationRequests = useMemo(
    () => requestPages?.pages.flatMap((page) => page.items) ?? [],
    [requestPages]
  );

  const internshipFilterOptions = useMemo(() => {
    const map = new Map<string, string>();
    for (const request of evaluationRequests) {
      map.set(request.internshipId, request.internshipName);
    }
    return [...map.entries()]
      .map(([id, name]) => ({ id, name }))
      .sort((a, b) => a.name.localeCompare(b.name, 'de'));
  }, [evaluationRequests]);

  const preceptorFilterOptions = useMemo(() => {
    const map = new Map<string, string>();
    for (const request of evaluationRequests) {
      map.set(request.preceptorUserId, request.preceptorDisplayName);
    }
    return [...map.entries()]
      .map(([id, name]) => ({ id, name }))
      .sort((a, b) => a.name.localeCompare(b.name, 'de'));
  }, [evaluationRequests]);

  const filteredRequests = useMemo(() => {
    let list = evaluationRequests;

    if (internshipFilter) {
      list = list.filter((request) => request.internshipId === internshipFilter);
    }

    if (preceptorFilter) {
      list = list.filter((request) => request.preceptorUserId === preceptorFilter);
    }

    if (statusFilter !== 'all') {
      list = list.filter((request) => request.status === statusFilter);
    }

    return list;
  }, [evaluationRequests, internshipFilter, preceptorFilter, statusFilter]);

  const updateFilters = (next: {
    internshipId?: string;
    preceptorId?: string;
    status?: RequestStatusFilter;
  }) => {
    navigate({
      to: '/training/evaluations',
      search: {
        internshipId:
          next.internshipId !== undefined
            ? next.internshipId || undefined
            : internshipFilter || undefined,
        preceptorId:
          next.preceptorId !== undefined
            ? next.preceptorId || undefined
            : preceptorFilter || undefined,
        status:
          next.status !== undefined
            ? next.status === 'all'
              ? undefined
              : next.status
            : statusFilter === 'all'
              ? undefined
              : statusFilter,
      },
    });
  };

  if (userLoading || requestsLoading) {
    return (
      <AppLayout>
        <div className="flex items-center justify-center gap-2 py-24 text-muted-foreground">
          <Loader2 className="h-5 w-5 animate-spin" />
          Wird geladen…
        </div>
      </AppLayout>
    );
  }

  if (!canViewTrainingEvaluations) {
    return (
      <AppLayout>
        <PageHeader title="Bewertungen" />
        <p className="text-sm text-muted-foreground">
          Sie haben keinen Zugang zu Bewertungsanfragen.
        </p>
      </AppLayout>
    );
  }

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader
          title="Bewertungen"
          action={
            canCreateManualEvaluation ? (
              <Button type="button" onClick={() => setManualOpen(true)}>
                Neue Bewertung
              </Button>
            ) : undefined
          }
        />

        <ManualEvaluationDialog
          open={manualOpen}
          onOpenChange={setManualOpen}
          returnTo={{
            search: {
              internshipId: internshipFilter || undefined,
              preceptorId: preceptorFilter || undefined,
              status: statusFilter === 'all' ? undefined : statusFilter,
            },
          }}
        />

        <div className="space-y-6">
          <div className="flex flex-wrap items-end gap-4 rounded-2xl border border-border/70 bg-card/60 p-4">
            <div className="min-w-[12rem] flex-1 space-y-2">
              <Label htmlFor="training-internship-filter">Praktikum</Label>
              <select
                id="training-internship-filter"
                className="flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                value={internshipFilter}
                onChange={(event) =>
                  updateFilters({ internshipId: event.target.value })
                }
              >
                <option value="">Alle Praktika</option>
                {internshipFilterOptions.map((internship) => (
                  <option key={internship.id} value={internship.id}>
                    {internship.name}
                  </option>
                ))}
              </select>
            </div>

            {showHandlerColumn && (
              <div className="min-w-[12rem] flex-1 space-y-2">
                <Label htmlFor="training-preceptor-filter">Begleiter</Label>
                <select
                  id="training-preceptor-filter"
                  className="flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  value={preceptorFilter}
                  onChange={(event) =>
                    updateFilters({ preceptorId: event.target.value })
                  }
                >
                  <option value="">Alle Begleiter</option>
                  {preceptorFilterOptions.map((preceptor) => (
                    <option key={preceptor.id} value={preceptor.id}>
                      {preceptor.name}
                    </option>
                  ))}
                </select>
              </div>
            )}

            <div className="min-w-[12rem] flex-1 space-y-2">
              <Label htmlFor="training-status-filter">Status</Label>
              <select
                id="training-status-filter"
                className="flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                value={statusFilter}
                onChange={(event) =>
                  updateFilters({
                    status: parseStatusFilter(event.target.value),
                  })
                }
              >
                <option value="all">Alle</option>
                <option value="pending">Offen</option>
                <option value="completed">Genehmigt</option>
                <option value="rejected">Abgelehnt</option>
              </select>
            </div>
          </div>

          <InternshipRequestListSections
            sections={[
              {
                requests: filteredRequests,
                counterpartyHeader: 'Antragsteller',
                counterpartyName: (request) => request.traineeDisplayName,
                counterpartySubtext: (request) => request.traineeHandle,
                actionLabel: (request) =>
                  request.status === 'pending' ? 'Bearbeiten' : 'Ansehen',
              },
            ]}
            showInternshipColumn={!internshipFilter}
            showHandlerColumn={showHandlerColumn && !preceptorFilter}
            emptyMessage="Keine Bewertungsanfragen für die gewählten Filter."
          />

          {hasNextPage && (
            <p className="text-center text-sm text-muted-foreground">
              <button
                type="button"
                className="underline underline-offset-4 hover:text-foreground disabled:opacity-50"
                disabled={isFetchingNextPage}
                onClick={() => void fetchNextPage()}
              >
                {isFetchingNextPage ? 'Wird geladen…' : 'Mehr laden'}
              </button>
            </p>
          )}
        </div>
      </div>
    </AppLayout>
  );
}
