import { useMemo } from 'react';
import { useQuery } from '@tanstack/react-query';
import { fetchMe } from '@/lib/auth';
import { fetchInternshipRequests } from '@/lib/api';
import { InternshipRequestListSections } from '@/routes/internship/request-list-sections';
import { Loader2 } from 'lucide-react';

export function InternshipApprovedPage() {
  const { data: user, isLoading: userLoading } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
  });

  const isTrainee = user?.permissions?.includes('internship_requests:self') ?? false;
  const isPreceptor = user?.permissions?.includes('internship_preceptor') ?? false;

  const { data: traineeRequests = [], isLoading: traineeLoading } = useQuery({
    queryKey: ['internship-requests', 'trainee'],
    queryFn: () => fetchInternshipRequests('trainee'),
    enabled: isTrainee,
  });

  const { data: preceptorRequests = [], isLoading: preceptorLoading } = useQuery({
    queryKey: ['internship-requests', 'preceptor'],
    queryFn: () => fetchInternshipRequests('preceptor'),
    enabled: isPreceptor,
  });

  const sections = useMemo(
    () =>
      [
        isPreceptor
          ? {
              title: 'Von Ihnen genehmigt',
              requests: preceptorRequests.filter((request) => request.status === 'completed'),
              counterpartyHeader: 'Antragsteller',
              counterpartyName: (request: (typeof preceptorRequests)[number]) =>
                request.traineeDisplayName,
              counterpartySubtext: (request: (typeof preceptorRequests)[number]) =>
                request.traineeHandle,
              actionLabel: 'Ansehen',
            }
          : null,
        isTrainee
          ? {
              title: isPreceptor ? 'Ihre genehmigten Anfragen' : undefined,
              requests: traineeRequests.filter((request) => request.status === 'completed'),
              counterpartyHeader: 'Praxisbegleiter',
              counterpartyName: (request: (typeof traineeRequests)[number]) =>
                request.preceptorDisplayName,
              counterpartySubtext: (request: (typeof traineeRequests)[number]) =>
                request.preceptorHandle,
              actionLabel: 'Ansehen',
            }
          : null,
      ].filter(Boolean) as Array<{
        title?: string;
        requests: typeof traineeRequests;
        counterpartyHeader: string;
        counterpartyName: (request: (typeof traineeRequests)[number]) => string;
        counterpartySubtext?: (request: (typeof traineeRequests)[number]) => string;
        actionLabel: string;
      }>,
    [isPreceptor, isTrainee, preceptorRequests, traineeRequests]
  );

  if (userLoading || traineeLoading || preceptorLoading) {
    return (
      <div className="flex items-center justify-center gap-2 py-16 text-muted-foreground">
        <Loader2 className="h-5 w-5 animate-spin" />
        Wird geladen…
      </div>
    );
  }

  return (
    <div className="space-y-4">
      <div>
        <h2 className="text-lg font-semibold tracking-tight">Genehmigte Anfragen</h2>
        <p className="mt-1 text-sm text-muted-foreground">
          Abgeschlossene Anfragen, gruppiert nach Praktikum.
        </p>
      </div>

      <InternshipRequestListSections
        sections={sections}
        emptyMessage="Keine genehmigten Anfragen vorhanden."
      />
    </div>
  );
}
