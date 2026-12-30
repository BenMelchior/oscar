import { useMemo, useState } from 'react';
import { Link, useNavigate, useSearch } from '@tanstack/react-router';
import { useMutation, useQueries, useQuery, useQueryClient } from '@tanstack/react-query';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Label } from '@/components/ui/label';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog';
import { Loader2, Pencil } from 'lucide-react';
import {
  createMemberInternship,
  fetchAdminMemberInternshipEvaluationStats,
  fetchInternships,
  fetchMemberInternships,
  fetchUsers,
} from '@/lib/admin-api';
import type { MemberInternshipEvaluationStats } from '@/lib/api';
import {
  computeIncidentsProgress,
  computeRequiredPointProgress,
  computeStandbyHoursProgress,
  computeTotalProgress,
  formatHoursCount,
  formatPercent,
} from '@/lib/member-internship-progress';

type InternshipStatus = 'active' | 'completed' | 'cancelled';
type ListStatusFilter = InternshipStatus | 'all';

function parseListStatusFilter(value: unknown): ListStatusFilter {
  if (value === 'completed' || value === 'cancelled' || value === 'all') {
    return value;
  }
  return 'active';
}

/** Local calendar date as YYYY-MM-DD for `<input type="date">`. */
function todayIsoDate(): string {
  const d = new Date();
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

/** ISO date YYYY-MM-DD → DD/MM/YYYY for display (no time, timezone-stable). */
function formatIsoDateDdMmYyyy(isoDate: string | null): string {
  if (!isoDate) return '—';
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(isoDate);
  if (!m) return isoDate;
  return `${m[3]}/${m[2]}/${m[1]}`;
}

function memberInternshipStatusLabel(status: InternshipStatus): string {
  switch (status) {
    case 'active':
      return 'Aktiv';
    case 'completed':
      return 'Abgeschlossen';
    case 'cancelled':
      return 'Abgebrochen';
  }
}

function memberInternshipStatusBadgeVariant(
  status: InternshipStatus
): 'success' | 'secondary' | 'destructive' {
  switch (status) {
    case 'active':
      return 'success';
    case 'completed':
      return 'secondary';
    case 'cancelled':
      return 'destructive';
  }
}

function listProgressPercent(stats: MemberInternshipEvaluationStats): number | null {
  const requiredProgress = computeRequiredPointProgress(stats.points);
  const standbyHoursProgress = computeStandbyHoursProgress(
    stats.completedStandbyHours,
    stats.requiredStandbyHours
  );
  const incidentsProgress = computeIncidentsProgress(
    stats.completedIncidents,
    stats.requiredIncidents
  );
  return computeTotalProgress(requiredProgress, standbyHoursProgress, incidentsProgress);
}

function listHoursLabel(stats: MemberInternshipEvaluationStats): string | null {
  if (stats.requiredStandbyHours == null || stats.requiredStandbyHours <= 0) {
    return null;
  }
  return `${formatHoursCount(stats.completedStandbyHours)} / ${formatHoursCount(stats.requiredStandbyHours)}`;
}

export function MemberInternshipsPage() {
  const navigate = useNavigate();
  const search = useSearch({ strict: false }) as {
    status?: string;
    memberId?: string;
    internshipId?: string;
    preceptorId?: string;
  };

  const statusFilter = parseListStatusFilter(search.status);
  const memberFilter = search.memberId?.trim() ?? '';
  const internshipFilter = search.internshipId?.trim() ?? '';
  const preceptorFilter = search.preceptorId?.trim() ?? '';

  const queryClient = useQueryClient();
  const [createOpen, setCreateOpen] = useState(false);
  const [userId, setUserId] = useState('');
  const [memberQuery, setMemberQuery] = useState('');
  const [internshipId, setInternshipId] = useState('');
  const [mainPreceptorUserId, setMainPreceptorUserId] = useState('');
  const [startedDate, setStartedDate] = useState(todayIsoDate());
  const [status, setStatus] = useState<InternshipStatus>('active');
  const [sendEmail, setSendEmail] = useState(true);

  const { data: memberInternships = [], isLoading } = useQuery({
    queryKey: ['lehrrettungswache', 'member-internships', statusFilter],
    queryFn: () => fetchMemberInternships(statusFilter),
  });

  const memberFilterOptions = useMemo(() => {
    const map = new Map<string, string>();
    for (const item of memberInternships) {
      map.set(item.userId, item.userDisplayName);
    }
    return [...map.entries()]
      .map(([id, name]) => ({ id, name }))
      .sort((a, b) => a.name.localeCompare(b.name, 'de'));
  }, [memberInternships]);

  const internshipFilterOptions = useMemo(() => {
    const map = new Map<string, string>();
    for (const item of memberInternships) {
      map.set(item.internshipId, item.internshipName);
    }
    return [...map.entries()]
      .map(([id, name]) => ({ id, name }))
      .sort((a, b) => a.name.localeCompare(b.name, 'de'));
  }, [memberInternships]);

  const preceptorFilterOptions = useMemo(() => {
    const map = new Map<string, string>();
    for (const item of memberInternships) {
      if (item.mainPreceptorUserId && item.mainPreceptorDisplayName) {
        map.set(item.mainPreceptorUserId, item.mainPreceptorDisplayName);
      }
    }
    return [...map.entries()]
      .map(([id, name]) => ({ id, name }))
      .sort((a, b) => a.name.localeCompare(b.name, 'de'));
  }, [memberInternships]);

  const filteredMemberInternships = useMemo(() => {
    let list = memberInternships;

    if (memberFilter) {
      list = list.filter((item) => item.userId === memberFilter);
    }
    if (internshipFilter) {
      list = list.filter((item) => item.internshipId === internshipFilter);
    }
    if (preceptorFilter) {
      list = list.filter((item) => item.mainPreceptorUserId === preceptorFilter);
    }

    return list;
  }, [memberInternships, memberFilter, internshipFilter, preceptorFilter]);

  const statsQueries = useQueries({
    queries: filteredMemberInternships.map((item) => ({
      queryKey: ['lehrrettungswache', 'member-internships', item.id, 'evaluation-stats'],
      queryFn: () => fetchAdminMemberInternshipEvaluationStats(item.id),
      enabled: !isLoading,
    })),
  });

  const statsByMemberInternshipId = useMemo(() => {
    const map = new Map<string, MemberInternshipEvaluationStats>();
    filteredMemberInternships.forEach((item, index) => {
      const stats = statsQueries[index]?.data;
      if (stats) {
        map.set(item.id, stats);
      }
    });
    return map;
  }, [filteredMemberInternships, statsQueries]);

  const updateFilters = (next: {
    status?: ListStatusFilter;
    memberId?: string;
    internshipId?: string;
    preceptorId?: string;
  }) => {
    const nextStatus = next.status ?? statusFilter;
    const nextMemberId = next.memberId !== undefined ? next.memberId : memberFilter;
    const nextInternshipId =
      next.internshipId !== undefined ? next.internshipId : internshipFilter;
    const nextPreceptorId = next.preceptorId !== undefined ? next.preceptorId : preceptorFilter;

    navigate({
      to: '/training/member-internships',
      search: {
        status: nextStatus === 'active' ? undefined : nextStatus,
        memberId: nextMemberId || undefined,
        internshipId: nextInternshipId || undefined,
        preceptorId: nextPreceptorId || undefined,
      },
    });
  };

  const { data: users = [] } = useQuery({
    queryKey: ['admin', 'users'],
    queryFn: fetchUsers,
  });

  const sortedActiveUsers = useMemo(
    () =>
      [...users]
        .filter((user) => user.isActive)
        .sort((a, b) => a.displayName.localeCompare(b.displayName)),
    [users]
  );
  const filteredUsers = useMemo(() => {
    const query = memberQuery.trim().toLowerCase();
    if (!query) return [];
    return sortedActiveUsers
      .filter((user) => {
        const haystack =
          `${user.firstname ?? ''} ${user.name ?? ''} ${user.displayName} ${user.handle}`.toLowerCase();
        return haystack.includes(query);
      })
      .slice(0, 5);
  }, [memberQuery, sortedActiveUsers]);
  const selectedUser = useMemo(
    () => sortedActiveUsers.find((user) => user.id === userId) ?? null,
    [sortedActiveUsers, userId]
  );
  const preceptorUsers = useMemo(
    () =>
      sortedActiveUsers
        .filter((user) => user.roles.includes('internship_preceptor'))
        .filter((user) => user.id !== userId)
        .sort((a, b) => a.displayName.localeCompare(b.displayName)),
    [sortedActiveUsers, userId]
  );

  const { data: internships = [] } = useQuery({
    queryKey: ['lehrrettungswache', 'internships'],
    queryFn: fetchInternships,
  });

  const createMutation = useMutation({
    mutationFn: () =>
      createMemberInternship({
        userId,
        internshipId,
        mainPreceptorUserId,
        startedAt: startedDate,
        status,
        sendEmail,
      }),
    onSuccess: () => {
      setCreateOpen(false);
      setUserId('');
      setMemberQuery('');
      setInternshipId('');
      setMainPreceptorUserId('');
      setStartedDate(todayIsoDate());
      setStatus('active');
      setSendEmail(true);
      queryClient.invalidateQueries({
        queryKey: ['lehrrettungswache', 'member-internships'],
      });
      queryClient.invalidateQueries({ queryKey: ['lehrrettungswache', 'internships'] });
    },
  });

  return (
    <AppLayout>
      <div className="space-y-6">
        <PageHeader
          title="Praktikanten"
          action={
            <Dialog open={createOpen} onOpenChange={setCreateOpen}>
              <DialogTrigger asChild>
                <Button>Neue Praktikanten</Button>
              </DialogTrigger>
              <DialogContent className="sm:max-w-xl">
                <DialogHeader>
                  <DialogTitle>Praktikanten starten</DialogTitle>
                </DialogHeader>
                <form
                  className="space-y-4"
                  onSubmit={(event) => {
                    event.preventDefault();
                    if (!userId || !internshipId || !mainPreceptorUserId || !startedDate) return;
                    createMutation.mutate();
                  }}
                >
                  <div>
                    <Label htmlFor="member-internship-user-search">
                      Mitglied (Name, Vorname oder Handle)
                    </Label>
                    <div className="mt-1.5 flex gap-2">
                      <input
                        id="member-internship-user-search"
                        type="text"
                        className="flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                        value={memberQuery}
                        onChange={(event) => {
                          setMemberQuery(event.target.value);
                          setUserId('');
                        }}
                        disabled={Boolean(selectedUser)}
                        required
                      />
                      {selectedUser && (
                        <Button
                          type="button"
                          variant="outline"
                          onClick={() => {
                            setUserId('');
                            setMemberQuery('');
                          }}
                        >
                          Ändern
                        </Button>
                      )}
                    </div>
                    {memberQuery.trim() && !selectedUser && (
                      <div className="mt-2 max-h-40 overflow-y-auto rounded-xl border border-border/70">
                        {filteredUsers.length === 0 ? (
                          <p className="px-3 py-2 text-sm text-muted-foreground">
                            Keine passenden Mitglieder.
                          </p>
                        ) : (
                          filteredUsers.map((user) => (
                            <button
                              key={user.id}
                              type="button"
                              onClick={() => {
                                setUserId(user.id);
                                setMemberQuery(user.displayName);
                              }}
                              className="block w-full px-3 py-2 text-left text-sm hover:bg-muted/50"
                            >
                              {user.displayName}
                            </button>
                          ))
                        )}
                      </div>
                    )}
                  </div>
                  <div>
                    <Label htmlFor="member-internship-template">Praktikum</Label>
                    <select
                      id="member-internship-template"
                      className="mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                      value={internshipId}
                      onChange={(event) => setInternshipId(event.target.value)}
                      required
                    >
                      <option value="">Praktikum auswählen</option>
                      {internships.map((internship) => (
                        <option key={internship.id} value={internship.id}>
                          {internship.name}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <Label htmlFor="member-internship-main-preceptor">Haupt-Praxisbegleiter</Label>
                    <select
                      id="member-internship-main-preceptor"
                      className="mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                      value={mainPreceptorUserId}
                      onChange={(event) => setMainPreceptorUserId(event.target.value)}
                      required
                    >
                      <option value="">Praxisbegleiter auswählen</option>
                      {preceptorUsers.map((user) => (
                        <option key={user.id} value={user.id}>
                          {user.displayName}
                        </option>
                      ))}
                    </select>
                    {preceptorUsers.length === 0 && (
                      <p className="mt-1.5 text-xs text-muted-foreground">
                        Keine Benutzer mit Praxisbegleiter-Berechtigung gefunden.
                      </p>
                    )}
                  </div>
                  <div className="grid gap-4 sm:grid-cols-2">
                    <div>
                      <Label htmlFor="member-internship-started-date">Gestartet am</Label>
                      <input
                        id="member-internship-started-date"
                        type="date"
                        className="mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                        value={startedDate}
                        onChange={(event) => setStartedDate(event.target.value)}
                        required
                      />
                    </div>
                  </div>
                  <div>
                    <Label htmlFor="member-internship-status">Status</Label>
                    <select
                      id="member-internship-status"
                      className="mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
                      value={status}
                      onChange={(event) => setStatus(event.target.value as InternshipStatus)}
                      required
                    >
                      <option value="active">Aktiv</option>
                      <option value="completed">Abgeschlossen</option>
                      <option value="cancelled">Abgebrochen</option>
                    </select>
                  </div>
                  <div className="flex items-start gap-3 rounded-xl border border-border/70 px-4 py-3">
                    <input
                      id="member-internship-send-email"
                      type="checkbox"
                      className="mt-1 h-4 w-4 rounded border border-input"
                      checked={sendEmail}
                      onChange={(event) => setSendEmail(event.target.checked)}
                    />
                    <div>
                      <Label htmlFor="member-internship-send-email" className="cursor-pointer">
                        E-Mail an Mitglied senden
                      </Label>
                    </div>
                  </div>
                  <div className="flex justify-end gap-2">
                    <DialogClose asChild>
                      <Button type="button" variant="outline">
                        Abbrechen
                      </Button>
                    </DialogClose>
                    <Button
                      type="submit"
                      disabled={
                        createMutation.isPending ||
                        !userId ||
                        !internshipId ||
                        !mainPreceptorUserId ||
                        !startedDate
                      }
                    >
                      {createMutation.isPending && (
                        <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                      )}
                      Speichern
                    </Button>
                  </div>
                </form>
              </DialogContent>
            </Dialog>
          }
        />

        <div className="flex flex-wrap items-end gap-4 rounded-2xl border border-border/70 bg-card/60 p-4">
          <div className="min-w-[12rem] flex-1 space-y-2">
            <Label htmlFor="member-internship-member-filter">Mitglied</Label>
            <select
              id="member-internship-member-filter"
              className="flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              value={memberFilter}
              onChange={(event) => updateFilters({ memberId: event.target.value })}
            >
              <option value="">Alle Mitglieder</option>
              {memberFilterOptions.map((member) => (
                <option key={member.id} value={member.id}>
                  {member.name}
                </option>
              ))}
            </select>
          </div>

          <div className="min-w-[12rem] flex-1 space-y-2">
            <Label htmlFor="member-internship-internship-filter">Praktikum</Label>
            <select
              id="member-internship-internship-filter"
              className="flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              value={internshipFilter}
              onChange={(event) => updateFilters({ internshipId: event.target.value })}
            >
              <option value="">Alle Praktika</option>
              {internshipFilterOptions.map((internship) => (
                <option key={internship.id} value={internship.id}>
                  {internship.name}
                </option>
              ))}
            </select>
          </div>

          <div className="min-w-[12rem] flex-1 space-y-2">
            <Label htmlFor="member-internship-preceptor-filter">Praxisbegleiter</Label>
            <select
              id="member-internship-preceptor-filter"
              className="flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              value={preceptorFilter}
              onChange={(event) => updateFilters({ preceptorId: event.target.value })}
            >
              <option value="">Alle Praxisbegleiter</option>
              {preceptorFilterOptions.map((preceptor) => (
                <option key={preceptor.id} value={preceptor.id}>
                  {preceptor.name}
                </option>
              ))}
            </select>
          </div>

          <div className="min-w-[12rem] flex-1 space-y-2">
            <Label htmlFor="member-internship-status-filter">Status</Label>
            <select
              id="member-internship-status-filter"
              className="flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              value={statusFilter}
              onChange={(event) =>
                updateFilters({
                  status: parseListStatusFilter(event.target.value),
                  memberId: '',
                  internshipId: '',
                  preceptorId: '',
                })
              }
            >
              <option value="active">Aktiv</option>
              <option value="completed">Abgeschlossen</option>
              <option value="cancelled">Abgebrochen</option>
              <option value="all">Alle</option>
            </select>
          </div>
        </div>

        <Card className="overflow-hidden">
          <CardContent className="p-0 overflow-x-auto">
            <table className="w-full text-sm">
              <thead className="bg-muted/50">
                <tr>
                  <th className="text-left px-4 py-3 font-medium">Mitglied</th>
                  <th className="text-left px-4 py-3 font-medium">Praktikum</th>
                  <th className="text-left px-4 py-3 font-medium">Praxisbegleiter</th>
                  <th className="text-left px-4 py-3 font-medium">Gestartet</th>
                  <th className="text-center px-4 py-3 font-medium">Fortschritt</th>
                  <th className="text-center px-4 py-3 font-medium">Stunden</th>
                  <th className="text-left px-4 py-3 font-medium">Status</th>
                  <th className="text-right px-4 py-3 font-medium w-14" aria-label="Aktionen" />
                </tr>
              </thead>
              <tbody>
                {isLoading ? (
                  <tr>
                    <td className="px-4 py-6 text-muted-foreground" colSpan={8}>
                      Lade Praktikanten...
                    </td>
                  </tr>
                ) : filteredMemberInternships.length === 0 ? (
                  <tr>
                    <td className="px-4 py-6 text-muted-foreground" colSpan={8}>
                      Keine Praktikanten für die gewählten Filter.
                    </td>
                  </tr>
                ) : (
                  filteredMemberInternships.map((item, index) => {
                    const stats = statsByMemberInternshipId.get(item.id);
                    const statsLoading = statsQueries[index]?.isLoading;
                    const progressPercent = stats ? listProgressPercent(stats) : null;
                    const hoursLabel = stats ? listHoursLabel(stats) : null;

                    return (
                    <tr key={item.id} className="border-t hover:bg-muted/20">
                      <td className="px-4 py-3">
                        <Link
                          to="/training/member-internships/$memberInternshipId"
                          params={{ memberInternshipId: item.id }}
                          className="font-medium text-primary underline-offset-4 hover:underline"
                        >
                          {item.userDisplayName}
                        </Link>
                      </td>
                      <td className="px-4 py-3">{item.internshipName}</td>
                      <td className="px-4 py-3">
                        {item.mainPreceptorDisplayName
                          ? `${item.mainPreceptorDisplayName} (${item.mainPreceptorHandle})`
                          : '—'}
                      </td>
                      <td className="px-4 py-3">{formatIsoDateDdMmYyyy(item.startedAt)}</td>
                      <td className="px-4 py-3 text-center tabular-nums">
                        {statsLoading ? (
                          <span className="text-muted-foreground">…</span>
                        ) : progressPercent != null ? (
                          `${formatPercent(progressPercent)} %`
                        ) : (
                          '—'
                        )}
                      </td>
                      <td className="px-4 py-3 text-center tabular-nums">
                        {statsLoading ? (
                          <span className="text-muted-foreground">…</span>
                        ) : (
                          hoursLabel
                        )}
                      </td>
                      <td className="px-4 py-3">
                        <Badge variant={memberInternshipStatusBadgeVariant(item.status)}>
                          {memberInternshipStatusLabel(item.status)}
                        </Badge>
                      </td>
                      <td className="px-4 py-3 text-right">
                        <Button size="icon" variant="ghost" className="h-8 w-8" asChild>
                          <Link
                            to="/training/member-internships/$memberInternshipId"
                            params={{ memberInternshipId: item.id }}
                            aria-label={`${item.userDisplayName} bearbeiten`}
                          >
                            <Pencil className="h-4 w-4" />
                          </Link>
                        </Button>
                      </td>
                    </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </CardContent>
        </Card>
      </div>
    </AppLayout>
  );
}
