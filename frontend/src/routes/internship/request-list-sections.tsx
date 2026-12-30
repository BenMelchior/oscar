import { Link } from '@tanstack/react-router';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import type { InternshipRequestListItem } from '@/lib/api';
import { formatTotalMinutes } from '@/lib/shift-blocks';

export function groupRequestsByInternship(
  requests: InternshipRequestListItem[]
): Array<[string, InternshipRequestListItem[]]> {
  const map = new Map<string, InternshipRequestListItem[]>();
  for (const request of requests) {
    const list = map.get(request.internshipName) ?? [];
    list.push(request);
    map.set(request.internshipName, list);
  }

  return [...map.entries()]
    .sort((a, b) => a[0].localeCompare(b[0], 'de'))
    .map(([name, items]) => [
      name,
      [...items].sort(
        (a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime()
      ),
    ]);
}

function formatCreatedAt(iso: string): string {
  return new Intl.DateTimeFormat('de-DE', {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(new Date(iso));
}

function requestStatusLabel(status: string): string {
  switch (status) {
    case 'pending':
      return 'Offen';
    case 'completed':
      return 'Genehmigt';
    case 'rejected':
      return 'Abgelehnt';
    default:
      return status;
  }
}

function requestStatusBadgeVariant(
  status: string
): 'success' | 'warning' | 'destructive' | 'outline' {
  switch (status) {
    case 'completed':
      return 'success';
    case 'rejected':
      return 'destructive';
    case 'pending':
      return 'warning';
    default:
      return 'outline';
  }
}

function sortRequests(requests: InternshipRequestListItem[]): InternshipRequestListItem[] {
  return [...requests].sort(
    (a, b) => new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime()
  );
}

export function InternshipRequestListSections({
  sections,
  emptyMessage,
  showInternshipColumn = true,
  showHandlerColumn = false,
}: {
  sections: Array<{
    title?: string;
    requests: InternshipRequestListItem[];
    counterpartyHeader: string;
    counterpartyName: (request: InternshipRequestListItem) => string;
    counterpartySubtext?: (request: InternshipRequestListItem) => string;
    actionLabel: string | ((request: InternshipRequestListItem) => string);
  }>;
  emptyMessage: string;
  showInternshipColumn?: boolean;
  showHandlerColumn?: boolean;
}) {
  const hasAny = sections.some((section) => section.requests.length > 0);

  if (!hasAny) {
    return (
      <Card className="border-dashed">
        <CardContent className="py-12 text-center text-sm text-muted-foreground">
          {emptyMessage}
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="space-y-8">
      {sections.map((section) => {
        if (section.requests.length === 0) return null;
        const requests = sortRequests(section.requests);

        return (
          <section key={section.title ?? 'default'} className="space-y-4">
            {section.title && (
              <h2 className="text-lg font-semibold tracking-tight">{section.title}</h2>
            )}
            <Card className="overflow-hidden">
              <CardContent className="p-0">
                <div className="overflow-x-auto">
                  <table className="w-full min-w-[44rem] border-collapse text-sm">
                    <thead>
                      <tr className="border-b border-border bg-muted/40">
                        <th className="px-4 py-3 text-left font-medium">
                          {section.counterpartyHeader}
                        </th>
                        {showInternshipColumn && (
                          <th className="px-4 py-3 text-left font-medium">Praktikum</th>
                        )}
                        {showHandlerColumn && (
                          <th className="px-4 py-3 text-left font-medium">Praxisbegleiter</th>
                        )}
                        <th className="px-4 py-3 text-left font-medium">Schichten</th>
                        <th className="px-4 py-3 text-left font-medium">Erstellt</th>
                        <th className="px-4 py-3 text-center font-medium">Status</th>
                        <th className="px-4 py-3 text-right font-medium">
                          <span className="sr-only">Aktion</span>
                        </th>
                      </tr>
                    </thead>
                    <tbody>
                      {requests.map((request) => (
                        <tr
                          key={request.id}
                          className="border-b border-border last:border-0 hover:bg-muted/20"
                        >
                          <td className="px-4 py-3.5">
                            <div className="font-medium">
                              {section.counterpartyName(request)}
                            </div>
                            {section.counterpartySubtext && (
                              <div className="text-xs text-muted-foreground">
                                {section.counterpartySubtext(request)}
                              </div>
                            )}
                          </td>
                          {showInternshipColumn && (
                            <td className="px-4 py-3.5 font-medium">
                              {request.internshipName}
                            </td>
                          )}
                          {showHandlerColumn && (
                            <td className="px-4 py-3.5">
                              <div className="font-medium">{request.preceptorDisplayName}</div>
                              <div className="text-xs text-muted-foreground">
                                {request.preceptorHandle}
                              </div>
                            </td>
                          )}
                          <td className="px-4 py-3.5 tabular-nums text-muted-foreground">
                            {request.captureMode === 'training'
                              ? 'Training'
                              : formatTotalMinutes(request.shiftTotalMinutes)}
                          </td>
                          <td className="px-4 py-3.5 whitespace-nowrap tabular-nums text-muted-foreground">
                            {formatCreatedAt(request.createdAt)}
                          </td>
                          <td className="px-4 py-3.5 text-center">
                            <Badge variant={requestStatusBadgeVariant(request.status)}>
                              {requestStatusLabel(request.status)}
                            </Badge>
                          </td>
                          <td className="px-4 py-3.5 text-right">
                            <Button asChild size="sm" variant="outline">
                              <Link
                                to="/internship/requests/$requestId"
                                params={{ requestId: request.id }}
                              >
                                {typeof section.actionLabel === 'function'
                                  ? section.actionLabel(request)
                                  : section.actionLabel}
                              </Link>
                            </Button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </CardContent>
            </Card>
          </section>
        );
      })}
    </div>
  );
}
