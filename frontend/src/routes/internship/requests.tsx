import { useMemo, useState } from 'react';
import { useNavigate, useSearch } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Label } from '@/components/ui/label';
import { fetchMe } from '@/lib/auth';
import {
  fetchInternshipRequests,
  fetchMyActiveMemberInternships,
} from '@/lib/api';
import { InternshipRequestListSections } from '@/routes/internship/request-list-sections';
import { Loader2, PlusCircle } from 'lucide-react';

type RequestStatusFilter = 'all' | 'pending' | 'completed' | 'rejected';

function parseStatusFilter(value: unknown): RequestStatusFilter {
  if (value === 'pending' || value === 'completed' || value === 'rejected') {
    return value;
  }
  return 'all';
}

export function InternshipRequestsPage() {
  const navigate = useNavigate();
  const search = useSearch({ strict: false }) as {
    memberInternshipId?: string;
    status?: string;
  };

  const statusFilter = parseStatusFilter(search.status);
  const memberInternshipFilter = search.memberInternshipId?.trim() ?? '';

  const [newRequestOpen, setNewRequestOpen] = useState(false);
  const [newRequestInternshipId, setNewRequestInternshipId] = useState('');

  const { data: user, isLoading: userLoading } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
  });

  const isTrainee = user?.permissions?.includes('internship_requests:self') ?? false;

  const { data: activeInternships = [], isLoading: internshipsLoading } = useQuery({
    queryKey: ['my-active-member-internships'],
    queryFn: fetchMyActiveMemberInternships,
    enabled: isTrainee,
  });

  const { data: traineeRequests = [], isLoading: requestsLoading } = useQuery({
    queryKey: ['internship-requests', 'trainee'],
    queryFn: () => fetchInternshipRequests('trainee'),
    enabled: isTrainee,
  });

  const filteredRequests = useMemo(() => {
    let list = traineeRequests;

    if (memberInternshipFilter) {
      list = list.filter((request) => request.memberInternshipId === memberInternshipFilter);
    }

    if (statusFilter !== 'all') {
      list = list.filter((request) => request.status === statusFilter);
    }

    return list;
  }, [traineeRequests, memberInternshipFilter, statusFilter]);

  const updateFilters = (next: { memberInternshipId?: string; status?: RequestStatusFilter }) => {
    navigate({
      to: '/internship/requests',
      search: {
        memberInternshipId:
          next.memberInternshipId !== undefined
            ? next.memberInternshipId || undefined
            : memberInternshipFilter || undefined,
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

  const openNewRequest = () => {
    if (activeInternships.length === 0) return;

    if (activeInternships.length === 1) {
      navigate({
        to: '/internship/new',
        search: { memberInternshipId: activeInternships[0].id },
      });
      return;
    }

    const preselected =
      memberInternshipFilter &&
      activeInternships.some((internship) => internship.id === memberInternshipFilter)
        ? memberInternshipFilter
        : activeInternships[0].id;
    setNewRequestInternshipId(preselected);
    setNewRequestOpen(true);
  };

  const continueToNewRequest = () => {
    if (!newRequestInternshipId) return;
    setNewRequestOpen(false);
    navigate({
      to: '/internship/new',
      search: { memberInternshipId: newRequestInternshipId },
    });
  };

  if (userLoading || internshipsLoading || requestsLoading) {
    return (
      <div className="flex items-center justify-center gap-2 py-16 text-muted-foreground">
        <Loader2 className="h-5 w-5 animate-spin" />
        Wird geladen…
      </div>
    );
  }

  if (!isTrainee) {
    return (
      <p className="text-sm text-muted-foreground">
        Sie haben keinen Zugang zu Praktikumsanfragen.
      </p>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold tracking-tight">Anfragen</h2>
          <p className="mt-1 text-sm text-muted-foreground">
            Alle Bewertungsanfragen Ihrer aktiven Praktika.
          </p>
        </div>
        <Button
          type="button"
          className="gap-2"
          disabled={activeInternships.length === 0}
          onClick={openNewRequest}
        >
          <PlusCircle className="h-4 w-4" />
          Neue Anfrage
        </Button>
      </div>

      <Dialog open={newRequestOpen} onOpenChange={setNewRequestOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Neue Anfrage</DialogTitle>
          </DialogHeader>
          <div className="space-y-2">
            <Label htmlFor="new-request-internship">Praktikum</Label>
            <select
              id="new-request-internship"
              className="flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              value={newRequestInternshipId}
              onChange={(event) => setNewRequestInternshipId(event.target.value)}
            >
              {activeInternships.map((internship) => (
                <option key={internship.id} value={internship.id}>
                  {internship.internshipName}
                </option>
              ))}
            </select>
            <p className="text-sm text-muted-foreground">
              Wählen Sie das Praktikum, für das Sie eine neue Bewertungsanfrage stellen möchten.
            </p>
          </div>
          <DialogFooter className="gap-2 sm:gap-0">
            <Button type="button" variant="outline" onClick={() => setNewRequestOpen(false)}>
              Abbrechen
            </Button>
            <Button type="button" disabled={!newRequestInternshipId} onClick={continueToNewRequest}>
              Weiter
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <div className="flex flex-wrap items-end gap-4 rounded-2xl border border-border/70 bg-card/60 p-4">
        <div className="min-w-[12rem] flex-1 space-y-2">
          <Label htmlFor="internship-filter">Praktikum</Label>
          <select
            id="internship-filter"
            className="flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            value={memberInternshipFilter}
            onChange={(event) =>
              updateFilters({ memberInternshipId: event.target.value })
            }
          >
            <option value="">Alle Praktika</option>
            {activeInternships.map((internship) => (
              <option key={internship.id} value={internship.id}>
                {internship.internshipName}
              </option>
            ))}
          </select>
        </div>

        <div className="min-w-[12rem] flex-1 space-y-2">
          <Label htmlFor="status-filter">Status</Label>
          <select
            id="status-filter"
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
            counterpartyHeader: 'Praxisbegleiter',
            counterpartyName: (request) => request.preceptorDisplayName,
            counterpartySubtext: (request) => request.preceptorHandle,
            actionLabel: 'Ansehen',
          },
        ]}
        showInternshipColumn={!memberInternshipFilter}
        emptyMessage="Keine Anfragen für die gewählten Filter."
      />
    </div>
  );
}
