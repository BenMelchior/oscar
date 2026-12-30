import { useQuery } from '@tanstack/react-query';
import { Link, useParams } from '@tanstack/react-router';
import {
  ArrowLeft,
  Clock,
  Loader2,
  MapPin,
  Siren,
  Truck,
} from 'lucide-react';

import { AppLayout } from '@/components/AppLayout';
import { InterventionAlarmMaps } from '@/components/InterventionAlarmMaps';
import { AlarmResponseCard } from '@/components/interventions/AlarmResponseCard';
import { AlarmRespondersCard } from '@/components/interventions/AlarmRespondersCard';
import { CalledShiftRoster } from '@/components/interventions/CalledShiftRoster';
import { Card, CardContent } from '@/components/ui/card';
import {
  fetchInterventionDetail,
  type InterventionDetail,
  type LastInterventionSummary,
} from '@/lib/api';
import { alarmResponseKeys, fetchAlarmResponses } from '@/lib/alarm-responses-api';
import { fetchMe } from '@/lib/auth';

function formatAlarmDateTime(alarmDatetime: string | null): string | null {
  if (!alarmDatetime) return null;
  const d = new Date(alarmDatetime);
  if (Number.isNaN(d.getTime())) return null;
  return d.toLocaleString('de-LU', {
    weekday: 'short',
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

function toMapIntervention(intervention: InterventionDetail): LastInterventionSummary {
  return {
    id: intervention.id,
    incidentNumber: intervention.incidentNumber,
    keyword: intervention.keyword,
    description: intervention.description,
    targetStreet: intervention.targetStreet,
    targetLocality: intervention.targetLocality,
    targetMunicipality: intervention.targetMunicipality,
    targetRegion: intervention.targetRegion,
    targetObject: intervention.targetObject,
    latitude: intervention.latitude,
    longitude: intervention.longitude,
    alarmDatetime: intervention.alarmDatetime,
    rosterId: intervention.rosterId,
  };
}

function MetaChip({
  icon,
  children,
}: {
  icon: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <span className="inline-flex items-center gap-2 rounded-full border border-white/20 bg-white/10 px-3.5 py-1.5 text-sm font-medium text-destructive-foreground sm:text-base">
      {icon}
      {children}
    </span>
  );
}

function InterventionHero({ data }: { data: InterventionDetail }) {
  const addressLine = [data.targetStreet?.trim(), data.targetLocality?.trim()]
    .filter(Boolean)
    .join(', ');
  const regionLine = [data.targetMunicipality?.trim(), data.targetRegion?.trim()]
    .filter(Boolean)
    .join(', ');
  const alarmTime = formatAlarmDateTime(data.alarmDatetime);

  return (
    <section className="overflow-hidden rounded-2xl border border-destructive/25 bg-gradient-to-br from-destructive to-destructive/85 text-destructive-foreground shadow-sm">
      <div className="space-y-5 px-6 py-6 sm:px-8 sm:py-8">
        <div className="flex items-start gap-4">
          <div className="mt-1 flex h-14 w-14 shrink-0 items-center justify-center rounded-2xl bg-destructive-foreground/15 sm:h-16 sm:w-16">
            <Siren className="h-7 w-7 sm:h-8 sm:w-8" aria-hidden />
          </div>
          <div className="min-w-0 flex-1 space-y-3">
            <h1 className="text-3xl font-bold tracking-tight sm:text-4xl lg:text-5xl">
              {data.keyword?.trim() || 'Einsatz'}
            </h1>
            {(addressLine || regionLine) && (
              <div className="flex items-start gap-3 text-destructive-foreground/90">
                <MapPin className="mt-1 h-5 w-5 shrink-0 sm:h-6 sm:w-6" aria-hidden />
                <div className="min-w-0 text-base leading-relaxed sm:text-lg lg:text-xl">
                  {addressLine ? <p>{addressLine}</p> : null}
                  {regionLine ? (
                    <p className={addressLine ? 'text-destructive-foreground/75' : undefined}>
                      {regionLine}
                    </p>
                  ) : null}
                </div>
              </div>
            )}
          </div>
        </div>

        <div className="flex flex-wrap gap-2.5">
          {alarmTime ? (
            <MetaChip icon={<Clock className="h-4 w-4 sm:h-5 sm:w-5" aria-hidden />}>{alarmTime}</MetaChip>
          ) : null}
          {data.resourceCalled?.trim() ? (
            <MetaChip icon={<Truck className="h-4 w-4 sm:h-5 sm:w-5" aria-hidden />}>
              {data.resourceCalled.trim()}
            </MetaChip>
          ) : null}
          <MetaChip icon={<Siren className="h-4 w-4 sm:h-5 sm:w-5" aria-hidden />}>
            Nr. {data.incidentNumber}
          </MetaChip>
        </div>
      </div>
    </section>
  );
}

export function InterventionDetailPage() {
  const params = useParams({ strict: false, shouldThrow: false });
  const alarmId = params?.alarmId ?? '';

  const { data: user } = useQuery({ queryKey: ['me'], queryFn: fetchMe });
  const { data, isLoading, error } = useQuery({
    queryKey: ['intervention-detail', alarmId],
    queryFn: () => fetchInterventionDetail(alarmId),
    enabled: alarmId.length > 0,
  });

  // A failed refetch keeps the cached detail in `data`: after switching to "not coming" the
  // 403 must hide it, not render above it.
  const canShowDetail = !!data && !error;
  // Same access rule as the detail, so it only loads once the detail did.
  const { data: summary } = useQuery({
    queryKey: alarmResponseKeys.summary(alarmId),
    queryFn: () => fetchAlarmResponses(alarmId),
    enabled: canShowDetail,
    staleTime: 30_000,
  });

  return (
    <AppLayout>
      <div className="mx-auto max-w-7xl space-y-6 pb-10">
        <Link
          to="/interventionlist"
          className="inline-flex items-center gap-2 text-base font-medium text-muted-foreground transition-colors hover:text-foreground"
        >
          <ArrowLeft className="h-5 w-5" />
          Einsätze
        </Link>

        {isLoading && (
          <div className="flex items-center justify-center gap-2 py-16">
            <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
            <span className="text-sm text-muted-foreground">Einsatz wird geladen…</span>
          </div>
        )}

        {error && (
          <Card className="border-destructive/50">
            <CardContent className="py-6 text-sm text-destructive">
              {(error as Error).message}
            </CardContent>
          </Card>
        )}

        {canShowDetail && (
          <div className="space-y-6">
            <InterventionHero data={data} />

            {data.calledShifts.map((cs) => (
              <CalledShiftRoster
                key={cs.shift.id}
                shift={cs.shift}
                unitName={cs.unitName || undefined}
                highlightUserId={user?.id ?? null}
              />
            ))}

            <div className="grid gap-6 xl:grid-cols-12 xl:items-start">
              <div className="xl:col-span-8">
                <InterventionAlarmMaps
                  intervention={toMapIntervention(data)}
                  detailsExpired={data.detailsExpired}
                />
              </div>

              <div className="space-y-5 xl:col-span-4">
                {data.description?.trim() ? (
                  <Card>
                    <CardContent className="space-y-3 px-6 py-5">
                      <h2 className="text-lg font-semibold text-foreground">Beschreibung</h2>
                      <p className="text-base leading-relaxed whitespace-pre-wrap text-muted-foreground">
                        {data.description.trim()}
                      </p>
                    </CardContent>
                  </Card>
                ) : null}

                {summary?.hasRound ? (
                  <>
                    <AlarmRespondersCard summary={summary} />
                    <AlarmResponseCard alarmId={alarmId} />
                  </>
                ) : null}
              </div>
            </div>
          </div>
        )}
      </div>
    </AppLayout>
  );
}
