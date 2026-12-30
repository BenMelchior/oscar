import { useMemo } from "react";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { useQuery } from "@tanstack/react-query";
import { AppLayout } from "@/components/AppLayout";
import { PageHeader } from "@/components/PageHeader";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { fetchMe } from "@/lib/auth";
import {
  activityKeys,
  fetchActivities,
  fetchActivityCategories,
  fetchActivityGroups,
  formatActivityTime,
  type ActivityListItem,
} from "@/lib/activities-api";
import {
  canManageActivities,
  canViewAllActivities,
} from "@/lib/activity-permissions";
import { SELECT_CLASS, groupSelectOptions } from "@/lib/activity-form";
import { type ActivitiesSearch } from "@/lib/activities-search";
import {
  ActivityClosedBadge,
  ParticipantCountsSummary,
  SurveyStateBadge,
} from "@/components/activities/ActivityBadges";
import { formatDayHeading, pad } from "@/lib/calendar-dates";
import {
  AlignLeft,
  ChevronLeft,
  ChevronRight,
  ClipboardList,
  Clock,
  Loader2,
  Plus,
  Users,
} from "lucide-react";

function monthKey(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}`;
}

function parseMonth(key: string): Date {
  const match = /^(\d{4})-(\d{2})$/.exec(key);
  if (!match) {
    const now = new Date();
    return new Date(now.getFullYear(), now.getMonth(), 1);
  }
  return new Date(Number(match[1]), Number(match[2]) - 1, 1);
}

function monthTitle(d: Date): string {
  return d.toLocaleDateString("de-LU", { month: "long", year: "numeric" });
}

function dayKey(iso: string): string {
  const d = new Date(iso);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function ActivitiesPage() {
  const search: ActivitiesSearch = useSearch({ from: "/activities" });
  const navigate = useNavigate();
  const { data: user } = useQuery({
    queryKey: ["me"],
    queryFn: fetchMe,
    staleTime: 60_000,
  });
  const canManage = canManageActivities(user?.permissions);
  const privileged = canViewAllActivities(user?.permissions);

  const monthStart = useMemo(() => parseMonth(search.month), [search.month]);
  const monthEnd = useMemo(
    () => new Date(monthStart.getFullYear(), monthStart.getMonth() + 1, 1),
    [monthStart],
  );
  const filters = useMemo(
    () => ({
      from: monthStart.toISOString(),
      to: monthEnd.toISOString(),
      groupId: search.groupId || undefined,
      categoryId: search.categoryId || undefined,
      status: search.status,
    }),
    [monthStart, monthEnd, search.groupId, search.categoryId, search.status],
  );

  const activitiesQuery = useQuery({
    queryKey: activityKeys.list(filters),
    queryFn: () => fetchActivities(filters),
    enabled: !!user,
    staleTime: 30_000,
  });
  const groupsQuery = useQuery({
    queryKey: activityKeys.groups,
    queryFn: fetchActivityGroups,
    enabled: !!user,
    staleTime: 60_000,
  });
  const categoriesQuery = useQuery({
    queryKey: activityKeys.categories,
    queryFn: fetchActivityCategories,
    enabled: !!user,
    staleTime: 60_000,
  });

  const setSearch = (patch: Partial<ActivitiesSearch>) => {
    navigate({ to: "/activities", search: { ...search, ...patch } });
  };
  const shiftMonth = (delta: number) => {
    const next = new Date(
      monthStart.getFullYear(),
      monthStart.getMonth() + delta,
      1,
    );
    setSearch({ month: monthKey(next) });
  };

  const grouped = useMemo(() => {
    const map = new Map<string, ActivityListItem[]>();
    for (const item of activitiesQuery.data ?? []) {
      const key = dayKey(item.startAt);
      const list = map.get(key);
      if (list) list.push(item);
      else map.set(key, [item]);
    }
    return Array.from(map.entries()).sort(([a], [b]) => a.localeCompare(b));
  }, [activitiesQuery.data]);

  const categories = (categoriesQuery.data ?? []).filter(
    (c) => c.isActive || c.id === search.categoryId,
  );

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Aktivitäten"
          action={
            canManage ? (
              <Button asChild>
                <Link
                  to="/activities/new"
                  search={{ calendarId: "", eventUid: "", occurrenceStart: "" }}
                >
                  <Plus className="mr-2 h-4 w-4" />
                  Neue Aktivität
                </Link>
              </Button>
            ) : undefined
          }
        />

        <Card>
          <CardContent className="flex flex-col gap-3 p-4 lg:flex-row lg:items-center lg:justify-between">
            <div className="flex items-center gap-2">
              <Button
                variant="outline"
                size="icon"
                aria-label="Vorheriger Monat"
                onClick={() => shiftMonth(-1)}
              >
                <ChevronLeft className="h-4 w-4" />
              </Button>
              <Button
                variant="outline"
                onClick={() => setSearch({ month: "" })}
              >
                Heute
              </Button>
              <Button
                variant="outline"
                size="icon"
                aria-label="Nächster Monat"
                onClick={() => shiftMonth(1)}
              >
                <ChevronRight className="h-4 w-4" />
              </Button>
              <span className="ml-2 text-base font-semibold capitalize">
                {monthTitle(monthStart)}
              </span>
            </div>
            <div className="grid gap-2 sm:grid-cols-3">
              <select
                className={SELECT_CLASS}
                aria-label="Gruppe"
                value={search.groupId}
                onChange={(e) => setSearch({ groupId: e.target.value })}
              >
                <option value="">Alle Gruppen</option>
                {groupSelectOptions(groupsQuery.data ?? []).map((g) => (
                  <option key={g.id} value={g.id}>
                    {g.label}
                  </option>
                ))}
              </select>
              <select
                className={SELECT_CLASS}
                aria-label="Kategorie"
                value={search.categoryId}
                onChange={(e) => setSearch({ categoryId: e.target.value })}
              >
                <option value="">Alle Kategorien</option>
                {categories.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
              <select
                className={SELECT_CLASS}
                aria-label="Status"
                value={search.status}
                onChange={(e) =>
                  setSearch({
                    status:
                      e.target.value === "open" || e.target.value === "closed"
                        ? e.target.value
                        : "all",
                  })
                }
              >
                <option value="all">Alle</option>
                <option value="open">Offen</option>
                <option value="closed">Abgeschlossen</option>
              </select>
            </div>
          </CardContent>
        </Card>

        {activitiesQuery.isLoading ? (
          <div className="flex items-center justify-center py-16 text-muted-foreground">
            <Loader2 className="h-8 w-8 animate-spin" aria-hidden />
          </div>
        ) : activitiesQuery.error ? (
          <Alert variant="destructive">
            {activitiesQuery.error instanceof Error
              ? activitiesQuery.error.message
              : "Aktivitäten konnten nicht geladen werden"}
          </Alert>
        ) : grouped.length === 0 ? (
          <Card>
            <CardContent className="flex flex-col items-center justify-center py-14 text-center">
              <ClipboardList className="h-10 w-10 text-muted-foreground/70" />
              <p className="mt-3 text-sm text-muted-foreground">
                Keine Aktivitäten in diesem Monat.
              </p>
            </CardContent>
          </Card>
        ) : (
          <div className="space-y-6">
            {grouped.map(([key, items]) => (
              <section key={key} className="space-y-2">
                <h2 className="text-sm font-semibold uppercase tracking-wide text-muted-foreground">
                  {formatDayHeading(new Date(items[0].startAt))}
                </h2>
                <Card className="overflow-hidden">
                  <CardContent className="divide-y p-0">
                    {items.map((item) => (
                      <ActivityRow
                        key={item.id}
                        item={item}
                        privileged={privileged}
                      />
                    ))}
                  </CardContent>
                </Card>
              </section>
            ))}
          </div>
        )}
      </div>
    </AppLayout>
  );
}

function ActivityRow({
  item,
  privileged,
}: {
  item: ActivityListItem;
  privileged: boolean;
}) {
  return (
    <div className="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-center sm:justify-between">
      <div className="min-w-0 space-y-1.5">
        <div className="flex flex-wrap items-center gap-2">
          <Link
            to="/activities/$activityId"
            params={{ activityId: item.id }}
            className="font-semibold hover:underline"
          >
            {item.categoryName}
          </Link>
          <ActivityClosedBadge closedAt={item.closedAt} />
          <SurveyStateBadge state={item.surveyState} />
        </div>
        <div className="space-y-1 text-sm text-muted-foreground">
          <p className="flex items-center gap-2">
            <Clock className="h-4 w-4 shrink-0" />
            {formatActivityTime(item.startAt)} –{" "}
            {formatActivityTime(item.endAt)}
          </p>
          <p className="flex items-center gap-2">
            <Users className="h-4 w-4 shrink-0" />
            <span className="truncate">{item.groupName}</span>
          </p>
          {item.description ? (
            <p className="flex items-center gap-2">
              <AlignLeft className="h-4 w-4 shrink-0" />
              <span className="truncate">{item.description}</span>
            </p>
          ) : null}
        </div>
      </div>
      <div className="flex shrink-0 flex-wrap items-center gap-3 text-sm">
        {privileged && item.counts ? (
          <ParticipantCountsSummary counts={item.counts} />
        ) : null}
      </div>
    </div>
  );
}
