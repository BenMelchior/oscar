import { Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';

import { Card, CardContent } from '@/components/ui/card';
import { fetchRecentInterventions } from '@/lib/api';
import { fetchMe } from '@/lib/auth';
import { recentInterventionsTitle } from '@/lib/overview-dashboard';
import { canOpenIntervention, canViewAlarms } from '@/lib/alarm-permissions';

export function RecentInterventionsCard({ hours }: { hours: number }) {
  const { data: user } = useQuery({ queryKey: ['me'], queryFn: fetchMe });

  const { data, isLoading, error } = useQuery({
    queryKey: ['recent-interventions', hours],
    queryFn: fetchRecentInterventions,
    enabled: canViewAlarms(user?.permissions),
    refetchInterval: 60_000,
  });

  const interventions = data ?? [];

  if (isLoading || error || interventions.length === 0) {
    return null;
  }

  return (
    <section>
      <h2 className="mb-4 text-lg font-semibold">{recentInterventionsTitle(hours)}</h2>
      <Card className="overflow-hidden">
        <CardContent className="p-0">
          <div className="divide-y divide-border">
            {interventions.map((intervention) => {
              const content = (
                <div className="min-w-0">
                  <p className="font-medium text-foreground">
                    {intervention.keyword?.trim() || 'Einsatz'}
                  </p>
                  <p className="text-sm text-muted-foreground">
                    {intervention.resourceCalled?.trim() || '—'} · {intervention.incidentNumber}
                  </p>
                </div>
              );

              return canOpenIntervention(user?.permissions, intervention) ? (
                <Link
                  key={intervention.id}
                  to="/interventionlist/$alarmId"
                  params={{ alarmId: intervention.id }}
                  className="flex flex-col gap-1 px-5 py-4 transition-colors hover:bg-muted/30 sm:flex-row sm:items-center sm:justify-between"
                >
                  {content}
                </Link>
              ) : (
                <div
                  key={intervention.id}
                  className="flex flex-col gap-1 px-5 py-4 sm:flex-row sm:items-center sm:justify-between"
                >
                  {content}
                </div>
              );
            })}
          </div>
        </CardContent>
      </Card>
    </section>
  );
}
