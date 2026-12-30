import { useEffect, useMemo, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link, useLocation, useNavigate } from '@tanstack/react-router';
import { fetchMe, fetchMyAvatarBlob, logout } from '@/lib/auth';
import { alarmResponseKeys } from '@/lib/alarm-responses-api';
import { useInstance } from '@/lib/instance';
import { AlarmResponseOverlay } from '@/components/interventions/AlarmResponseOverlay';
import {
  fetchInternshipRequests,
  fetchMyActiveMemberInternships,
  subscribeToLiveNotifications,
  type InternshipRequestListItem,
  type LiveInternshipRequestCompletedNotification,
  type LiveInternshipRequestNotification,
  type LiveInternshipRequestRejectedNotification,
  type LiveNotification,
} from '@/lib/api';
import {
  ADMIN_AREA_PERMISSIONS,
  ADMIN_USERS_ACCESS_PERMISSIONS,
  ALARM_FEEDBACK_RULES_MANAGE_PERMISSION,
  CALENDARS_MANAGE_PERMISSION,
  INTERNSHIP_PRECEPTOR_PERMISSION,
  TRAINING_AREA_PERMISSIONS,
  TRAINING_CATEGORIES_READ_PERMISSIONS,
  TRAINING_EVALUATIONS_READ_PERMISSIONS,
  TRAINING_EVALUATION_POINTS_READ_PERMISSIONS,
  TRAINING_INTERNSHIPS_READ_PERMISSIONS,
  TRAINING_MEMBER_INTERNSHIPS_READ_PERMISSIONS,
  VEHICLES_ACCESS_PERMISSIONS,
} from '@/lib/route-guards';
import { useOpenInternshipRequestCount, usePendingEvaluationRequestCount } from '@/lib/internship-request-count';
import { useOpenSurveys } from '@/lib/activity-survey-count';
import { ACTIVITIES_MANAGE_CATEGORIES_PERMISSION } from '@/lib/activity-permissions';
import { OscarWordmark } from '@/components/brand/OscarLogo';
import { SOURCE_CODE_URL } from '@/lib/source-code';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import {
  Sheet,
  SheetContent,
  SheetHeader,
  SheetTitle,
  SheetTrigger,
} from '@/components/ui/sheet';
import {
  Building2,
  Calendar,
  CalendarCog,
  CalendarDays,
  ChevronDown,
  Clock,
  Bell,
  Briefcase,
  ClipboardCheck,
  ClipboardList,
  Code,
  GraduationCap,
  List,
  LayoutDashboard,
  LogOut,
  Menu,
  Monitor,
  Settings,
  Shield,
  Star,
  Tags,
  BellRing,
  Car,
  User,
  Users,
  UsersRound,
} from 'lucide-react';

interface NavItem {
  to: string;
  label: string;
  icon: React.ReactNode;
  requiresAnyOf?: string[];
}

interface NavCategory {
  label: string;
  icon: React.ReactNode;
  requiresAnyOf?: string[];
  items: NavItem[];
}

const navItems: (NavItem | NavCategory)[] = [
  { to: '/', label: 'Übersicht', icon: <LayoutDashboard className="h-[1.125rem] w-[1.125rem]" /> },
  {
    to: '/shifts',
    label: 'Meine Schichten',
    icon: <Clock className="h-[1.125rem] w-[1.125rem]" />,
    requiresAnyOf: ['rosters:read'],
  },
  { to: '/rosters', label: 'Dienstpläne', icon: <Calendar className="h-[1.125rem] w-[1.125rem]" /> },
  { to: '/calendars', label: 'Kalender', icon: <CalendarDays className="h-[1.125rem] w-[1.125rem]" /> },
  { to: '/activities', label: 'Aktivitäten', icon: <ClipboardCheck className="h-[1.125rem] w-[1.125rem]" /> },
  {
    to: '/interventionlist',
    label: 'Einsätze',
    icon: <List className="h-[1.125rem] w-[1.125rem]" />,
    requiresAnyOf: ['alarms:see_own', 'alarms:see_all', 'alarms:read'],
  },
  {
    label: 'Lehrrettungswache',
    icon: <ClipboardList className="h-[1.125rem] w-[1.125rem]" />,
    requiresAnyOf: [...TRAINING_AREA_PERMISSIONS],
    items: [
      {
        to: '/training/evaluations',
        label: 'Bewertungen',
        icon: <ClipboardList className="h-4 w-4" />,
        requiresAnyOf: [...TRAINING_EVALUATIONS_READ_PERMISSIONS],
      },
      {
        to: '/training/member-internships',
        label: 'Praktikanten',
        icon: <Users className="h-4 w-4" />,
        requiresAnyOf: [...TRAINING_MEMBER_INTERNSHIPS_READ_PERMISSIONS],
      },
      {
        to: '/training/internships',
        label: 'Praktika',
        icon: <ClipboardList className="h-4 w-4" />,
        requiresAnyOf: [...TRAINING_INTERNSHIPS_READ_PERMISSIONS],
      },
      {
        to: '/training/evaluation-points',
        label: 'Bewertungspunkte',
        icon: <Star className="h-4 w-4" />,
        requiresAnyOf: [...TRAINING_EVALUATION_POINTS_READ_PERMISSIONS],
      },
      {
        to: '/training/categories',
        label: 'Kategorien',
        icon: <Tags className="h-4 w-4" />,
        requiresAnyOf: [...TRAINING_CATEGORIES_READ_PERMISSIONS],
      },
    ],
  },
  {
    label: 'Verwaltung',
    icon: <Briefcase className="h-[1.125rem] w-[1.125rem]" />,
    requiresAnyOf: [...ADMIN_USERS_ACCESS_PERMISSIONS, 'groups:read', ...VEHICLES_ACCESS_PERMISSIONS],
    items: [
      {
        to: '/admin/users',
        label: 'Benutzer',
        icon: <Users className="h-4 w-4" />,
        requiresAnyOf: [...ADMIN_USERS_ACCESS_PERMISSIONS],
      },
      { to: '/admin/groups', label: 'Gruppen', icon: <UsersRound className="h-4 w-4" />, requiresAnyOf: ['groups:read'] },
      {
        to: '/admin/vehicles',
        label: 'Fahrzeuge',
        icon: <Car className="h-4 w-4" />,
        requiresAnyOf: [...VEHICLES_ACCESS_PERMISSIONS],
      },
    ],
  },
  {
    label: 'Administration',
    icon: <Settings className="h-[1.125rem] w-[1.125rem]" />,
    requiresAnyOf: [...ADMIN_AREA_PERMISSIONS],
    items: [
      { to: '/admin/entities', label: 'Einheiten', icon: <Building2 className="h-4 w-4" />, requiresAnyOf: ['entities:read'] },
      { to: '/admin/roles', label: 'Rollen', icon: <Shield className="h-4 w-4" />, requiresAnyOf: ['roles:read'] },
      {
        to: '/admin/kiosk-displays',
        label: 'Kiosk-Anzeigen',
        icon: <Monitor className="h-4 w-4" />,
        requiresAnyOf: ['kiosk_displays:manage'],
      },
      {
        to: '/admin/calendars',
        label: 'Kalender',
        icon: <CalendarCog className="h-4 w-4" />,
        requiresAnyOf: [CALENDARS_MANAGE_PERMISSION],
      },
      {
        to: '/admin/activity-categories',
        label: 'Aktivitätskategorien',
        icon: <Tags className="h-4 w-4" />,
        requiresAnyOf: [ACTIVITIES_MANAGE_CATEGORIES_PERMISSION],
      },
      {
        to: '/admin/alarm-feedback-rules',
        label: 'Rückmeldung',
        icon: <BellRing className="h-4 w-4" />,
        requiresAnyOf: [ALARM_FEEDBACK_RULES_MANAGE_PERMISSION],
      },
      { to: '/admin/audit', label: 'Audit', icon: <ClipboardList className="h-4 w-4" />, requiresAnyOf: ['audit_logs:read'] },
    ],
  },
];

function NavLinks({
  onNavigate,
  user,
}: {
  onNavigate?: () => void;
  user?: {
    permissions?: string[];
    activeMemberInternship?: { id: string } | null;
  };
}) {
  const location = useLocation();

  const isTrainee = user?.permissions?.includes('internship_requests:self') ?? false;

  const { data: activeInternships = [] } = useQuery({
    queryKey: ['my-active-member-internships'],
    queryFn: fetchMyActiveMemberInternships,
    enabled: isTrainee,
  });

  const hasActiveInternships = activeInternships.length > 0;

  const { count: pendingEvaluationCount } = usePendingEvaluationRequestCount(!!user);
  const { unansweredCount: openSurveyCount } = useOpenSurveys(!!user);

  const canShowCategory = (cat: NavCategory) =>
    !cat.requiresAnyOf || cat.requiresAnyOf.some((p) => user?.permissions?.includes(p));

  const canShowItem = (item: NavItem) =>
    !item.requiresAnyOf || item.requiresAnyOf.some((p) => user?.permissions?.includes(p));

  const mainItems = navItems.filter((e): e is NavItem => !('items' in e));
  const categories = navItems.filter((e): e is NavCategory => 'items' in e);

  const isCategoryActive = (cat: NavCategory) =>
    cat.items.some(
      (item) =>
        location.pathname === item.to ||
        location.pathname.startsWith(item.to + '/')
    );

  const [expanded, setExpanded] = useState<Record<string, boolean>>(() => {
    const init: Record<string, boolean> = {};
    categories.forEach((cat) => {
      init[cat.label] = isCategoryActive(cat);
    });
    if (hasActiveInternships && location.pathname.startsWith('/internship')) {
      init.Praktikum = true;
    }
    return init;
  });

  useEffect(() => {
    setExpanded((prev) => {
      let next = prev;
      categories.forEach((cat) => {
        if (canShowCategory(cat) && isCategoryActive(cat) && !prev[cat.label]) {
          next = { ...next, [cat.label]: true };
        }
      });
      if (hasActiveInternships && location.pathname.startsWith('/internship') && !prev.Praktikum) {
        next = { ...next, Praktikum: true };
      }
      return next;
    });
  }, [location.pathname, hasActiveInternships]);

  const toggleCategory = (label: string) => {
    setExpanded((prev) => ({ ...prev, [label]: !prev[label] }));
  };

  const navLinkBase = 'flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition-all duration-200';
  const navInactive = 'text-muted-foreground hover:bg-accent/70 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring';
  const navActive = 'bg-brand-gradient text-white shadow-md shadow-brand-blue/25';
  const navActiveSubtle = 'bg-accent text-accent-foreground [&_svg]:text-inherit';
  const isPraktikumActive = location.pathname.startsWith('/internship');
  const isPraktikumOpen = expanded.Praktikum ?? isPraktikumActive;

  return (
    <nav className="flex flex-col gap-6 px-1" aria-label="Main navigation">
      <div className="space-y-0.5">
        {mainItems
          .filter((item) => !item.requiresAnyOf || canShowItem(item))
          .map((item) => {
            const isActive = location.pathname === item.to;
            return (
              <Link
                key={item.to}
                to={item.to}
                onClick={onNavigate}
                className={`${navLinkBase} ${isActive ? navActive : navInactive}`}
              >
                {item.icon}
                <span className="min-w-0 flex-1">{item.label}</span>
                {item.to === '/activities' && openSurveyCount > 0 && (
                  <span
                    className="ml-auto inline-flex min-w-[1.25rem] items-center justify-center rounded-full bg-destructive px-1.5 py-0.5 text-[10px] font-semibold leading-none text-destructive-foreground"
                    aria-label={`${openSurveyCount} offene Umfragen`}
                  >
                    {openSurveyCount > 99 ? '99+' : openSurveyCount}
                  </span>
                )}
              </Link>
            );
          })}
        {hasActiveInternships && (
          <div className="space-y-0.5">
            <button
              type="button"
              onClick={() => toggleCategory('Praktikum')}
              className={`${navLinkBase} w-full justify-between text-left ${isPraktikumActive ? navActive : navInactive}`}
              aria-expanded={isPraktikumOpen}
              aria-controls="nav-cat-praktikum"
            >
              <span className="flex items-center gap-3">
                <GraduationCap className="h-[1.125rem] w-[1.125rem] shrink-0" />
                Praktikum
              </span>
              <ChevronDown
                className={`h-4 w-4 shrink-0 transition-transform duration-200 ${isPraktikumOpen ? 'rotate-180' : ''}`}
              />
            </button>
            <div
              id="nav-cat-praktikum"
              role="region"
              aria-label="Praktikum submenu"
              className={`grid transition-all duration-200 ${isPraktikumOpen ? 'grid-rows-[1fr] opacity-100' : 'grid-rows-[0fr] opacity-0'}`}
            >
              <div className="min-h-0 overflow-hidden">
                <div className="mt-1 space-y-0.5 border-l-2 border-primary/20 pl-3 ml-2.5">
                  <Link
                    to="/internship/requests"
                    onClick={onNavigate}
                    className={`${navLinkBase} py-2 ${
                      location.pathname === '/internship/requests' ||
                      location.pathname.startsWith('/internship/requests/')
                        ? navActiveSubtle
                        : navInactive
                    }`}
                  >
                    <ClipboardList className="h-4 w-4 shrink-0 opacity-80" />
                    <span className="min-w-0 flex-1">Anfragen</span>
                  </Link>
                  {activeInternships.map((internship) => {
                    const internshipPath = `/internship/my-internships/${internship.id}`;
                    const itemActive = location.pathname === internshipPath;
                    return (
                      <Link
                        key={internship.id}
                        to="/internship/my-internships/$memberInternshipId"
                        params={{ memberInternshipId: internship.id }}
                        onClick={onNavigate}
                        className={`${navLinkBase} py-2 ${itemActive ? navActiveSubtle : navInactive}`}
                      >
                        <GraduationCap className="h-4 w-4 shrink-0 opacity-80" />
                        <span className="min-w-0 flex-1 truncate">{internship.internshipName}</span>
                      </Link>
                    );
                  })}
                </div>
              </div>
            </div>
          </div>
        )}
      </div>

      {categories.map((cat) => {
        if (!canShowCategory(cat)) return null;
        const visibleItems = cat.items.filter(canShowItem);
        if (visibleItems.length === 0) return null;

        const isOpen = expanded[cat.label] ?? isCategoryActive(cat);

        return (
          <div key={cat.label} className="space-y-0.5">
            <button
              type="button"
              onClick={() => toggleCategory(cat.label)}
              className={`${navLinkBase} w-full justify-between text-left ${navInactive}`}
              aria-expanded={isOpen}
              aria-controls={`nav-cat-${cat.label}`}
            >
              <span className="flex items-center gap-3">
                {cat.icon}
                {cat.label}
              </span>
              <ChevronDown
                className={`h-4 w-4 shrink-0 transition-transform duration-200 ${isOpen ? 'rotate-180' : ''}`}
              />
            </button>
            <div
              id={`nav-cat-${cat.label}`}
              role="region"
              aria-label={`${cat.label} submenu`}
              className={`grid transition-all duration-200 ${isOpen ? 'grid-rows-[1fr] opacity-100' : 'grid-rows-[0fr] opacity-0'}`}
            >
              <div className="min-h-0 overflow-hidden">
                <div className="mt-1 space-y-0.5 border-l-2 border-primary/20 pl-3 ml-2.5">
                  {visibleItems.map((item) => {
                    const itemActive =
                      location.pathname === item.to ||
                      location.pathname.startsWith(item.to + '/');
                    return (
                      <Link
                        key={item.to}
                        to={item.to}
                        onClick={onNavigate}
                        className={`${navLinkBase} py-2 ${itemActive ? navActiveSubtle : navInactive}`}
                      >
                        {item.icon}
                        <span className="min-w-0 flex-1">{item.label}</span>
                        {item.to === '/training/evaluations' && pendingEvaluationCount > 0 && (
                          <span
                            className="ml-auto inline-flex min-w-[1.25rem] items-center justify-center rounded-full bg-destructive px-1.5 py-0.5 text-[10px] font-semibold leading-none text-destructive-foreground"
                            aria-label={`${pendingEvaluationCount} offene Anfragen`}
                          >
                            {pendingEvaluationCount > 99 ? '99+' : pendingEvaluationCount}
                          </span>
                        )}
                      </Link>
                    );
                  })}
                </div>
              </div>
            </div>
          </div>
        );
      })}
    </nav>
  );
}

interface AppLayoutProps {
  children: React.ReactNode;
}

const TRAINEE_NOTIFICATION_WINDOW_MS = 30 * 24 * 60 * 60 * 1000;
const EMPTY_INTERNSHIP_REQUESTS: InternshipRequestListItem[] = [];

function isRecentTraineeRequestUpdate(completedAt: string | null): boolean {
  if (!completedAt) return false;
  const completedAtMs = Date.parse(completedAt);
  if (Number.isNaN(completedAtMs)) return false;
  return Date.now() - completedAtMs <= TRAINEE_NOTIFICATION_WINDOW_MS;
}

function liveNotificationKey(item: LiveNotification): string {
  if (item.eventType === 'intervention_created') {
    return `alarm-${item.alarmId}`;
  }
  if (item.eventType === 'member_internship_assigned') {
    return `${item.eventType}-${item.memberInternshipId}`;
  }
  return `${item.eventType}-${item.requestId}`;
}

function dedupeNotifications(items: LiveNotification[]): LiveNotification[] {
  const seen = new Set<string>();
  return items.filter((item) => {
    const key = liveNotificationKey(item);
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}

function loadReadNotificationKeys(storageKey: string | null): Set<string> {
  if (!storageKey) return new Set();
  try {
    const raw = localStorage.getItem(storageKey);
    if (!raw) return new Set();
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return new Set();
    return new Set(parsed.filter((value): value is string => typeof value === 'string'));
  } catch {
    return new Set();
  }
}

function playNotificationSound() {
  try {
    const audioContext = new (window.AudioContext ||
      (window as Window & { webkitAudioContext?: typeof AudioContext }).webkitAudioContext)();
    const oscillator = audioContext.createOscillator();
    const gain = audioContext.createGain();
    oscillator.type = 'sine';
    oscillator.frequency.setValueAtTime(880, audioContext.currentTime);
    gain.gain.setValueAtTime(0.08, audioContext.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.001, audioContext.currentTime + 0.22);
    oscillator.connect(gain);
    gain.connect(audioContext.destination);
    oscillator.start();
    oscillator.stop(audioContext.currentTime + 0.22);
  } catch (error) {
    console.error('Could not play notification sound', error);
  }
}

export function AppLayout({ children }: AppLayoutProps) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [mobileOpen, setMobileOpen] = useState(false);
  const [liveStreamNotifications, setLiveStreamNotifications] = useState<LiveNotification[]>([]);
  const [hiddenNotificationKeys, setHiddenNotificationKeys] = useState<Set<string>>(
    () => new Set()
  );
  const [readNotificationKeys, setReadNotificationKeys] = useState<Set<string>>(() => new Set());
  const [soundEnabled, setSoundEnabled] = useState(true);
  const [vibrationEnabled, setVibrationEnabled] = useState(false);
  const { data: user, isLoading } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
  });
  const demo = useInstance().data?.demo;

  const isInternshipPreceptor = !!user?.permissions?.includes(INTERNSHIP_PRECEPTOR_PERMISSION);
  const canSubmitInternshipRequests = !!user?.permissions?.includes('internship_requests:self');
  // Every signed-in user subscribes: the backend filters targeted events per recipient, so
  // backup-group members without alarm permissions still get the interventionCreated toast
  // that asks for their Rückmeldung. (alarmResponseUpdated only reaches alarms:see_all holders
  // and, among other users with alarm visibility, that alarm's crew and backup group; the
  // answer card refreshes itself after its own PUT.)
  const canReceiveLiveNotifications = !isLoading && !!user;

  const { data: traineeRequestsData } = useQuery({
    queryKey: ['internship-requests', 'trainee'],
    queryFn: () => fetchInternshipRequests('trainee'),
    enabled: canSubmitInternshipRequests && !isLoading && !!user,
  });
  const traineeRequests = traineeRequestsData ?? EMPTY_INTERNSHIP_REQUESTS;

  const { pendingRequests: pendingPreceptorRequests } = useOpenInternshipRequestCount(
    !isLoading && !!user && isInternshipPreceptor
  );

  const apiNotifications = useMemo((): LiveNotification[] => {
    if (!user?.id) return [];

    const fromPreceptor: LiveInternshipRequestNotification[] = isInternshipPreceptor
      ? pendingPreceptorRequests.map((request) => ({
          eventType: 'internship_request_created',
          requestId: request.id,
          traineeName: request.traineeDisplayName,
          internshipName: request.internshipName,
        }))
      : [];

    const fromTrainee: Array<
      LiveInternshipRequestCompletedNotification | LiveInternshipRequestRejectedNotification
    > = canSubmitInternshipRequests
      ? traineeRequests
          .filter(
            (request) =>
              (request.status === 'completed' || request.status === 'rejected') &&
              isRecentTraineeRequestUpdate(request.completedAt)
          )
          .map((request) =>
            request.status === 'completed'
              ? {
                  eventType: 'internship_request_completed',
                  requestId: request.id,
                  preceptorName: request.preceptorDisplayName,
                  internshipName: request.internshipName,
                }
              : {
                  eventType: 'internship_request_rejected',
                  requestId: request.id,
                  preceptorName: request.preceptorDisplayName,
                  internshipName: request.internshipName,
                  rejectionReason: null,
                }
          )
      : [];

    return dedupeNotifications([...fromPreceptor, ...fromTrainee]);
  }, [
    user?.id,
    isInternshipPreceptor,
    pendingPreceptorRequests,
    canSubmitInternshipRequests,
    traineeRequests,
  ]);

  const notifications = useMemo(
    () =>
      dedupeNotifications([...apiNotifications, ...liveStreamNotifications]).filter(
        (item) => !hiddenNotificationKeys.has(liveNotificationKey(item))
      ),
    [apiNotifications, liveStreamNotifications, hiddenNotificationKeys]
  );

  const { data: headerAvatarBlob } = useQuery({
    queryKey: ['me', 'avatar'],
    queryFn: fetchMyAvatarBlob,
    enabled: !!user?.hasAvatar,
  });

  const [headerAvatarUrl, setHeaderAvatarUrl] = useState<string | null>(null);
  useEffect(() => {
    if (!user?.hasAvatar) {
      setHeaderAvatarUrl(null);
      return;
    }
    if (!headerAvatarBlob) {
      setHeaderAvatarUrl(null);
      return;
    }
    const url = URL.createObjectURL(headerAvatarBlob);
    setHeaderAvatarUrl(url);
    return () => URL.revokeObjectURL(url);
  }, [user?.hasAvatar, headerAvatarBlob]);

  const handleLogout = async () => {
    await logout();
    // Drop all cached query data so the next user on this browser cannot see
    // the previous user's alarms/rosters/personal data (F19).
    queryClient.clear();
    navigate({ to: '/auth/login' });
  };

  const closeMobile = () => setMobileOpen(false);
  const readNotificationsStorageKey = user ? `oscar_read_notifications:${user.id}` : null;
  const soundStorageKey = user ? `oscar_alarm_notification_sound:${user.id}` : null;
  const vibrationStorageKey = user ? `oscar_alarm_notification_vibration:${user.id}` : null;

  useEffect(() => {
    if (!readNotificationsStorageKey) return;
    setReadNotificationKeys(loadReadNotificationKeys(readNotificationsStorageKey));
    setHiddenNotificationKeys(new Set());
    setLiveStreamNotifications([]);
  }, [readNotificationsStorageKey]);

  const unreadCount = useMemo(
    () =>
      notifications.filter((item) => !readNotificationKeys.has(liveNotificationKey(item))).length,
    [notifications, readNotificationKeys]
  );

  useEffect(() => {
    if (!soundStorageKey) return;
    const raw = localStorage.getItem(soundStorageKey);
    setSoundEnabled(raw == null ? true : raw === '1');
  }, [soundStorageKey]);

  useEffect(() => {
    if (!vibrationStorageKey) return;
    const raw = localStorage.getItem(vibrationStorageKey);
    setVibrationEnabled(raw === '1');
  }, [vibrationStorageKey]);

  useEffect(() => {
    if (!canReceiveLiveNotifications) return;

    const controller = new AbortController();
    let retryTimer: ReturnType<typeof setTimeout> | null = null;
    let retryDelayMs = 2000;
    let consecutiveFailures = 0;

    const connect = async () => {
      try {
        await subscribeToLiveNotifications(
          {
            onMessage: (event) => {
              if (event.eventType === 'alarm_response_updated') {
                void queryClient.invalidateQueries({
                  queryKey: alarmResponseKeys.summary(event.alarmId),
                });
                void queryClient.invalidateQueries({
                  queryKey: alarmResponseKeys.mine(event.alarmId),
                });
                void queryClient.invalidateQueries({ queryKey: alarmResponseKeys.pending });
                // A new round (first alarm or follow-up) brings up the overlay and dashboard box.
                void queryClient.invalidateQueries({ queryKey: alarmResponseKeys.open });
                return;
              }
              const notification: LiveNotification = event;
              const key = liveNotificationKey(notification);
              setLiveStreamNotifications((prev) => {
                const deduped = prev.filter((item) => liveNotificationKey(item) !== key);
                return [notification, ...deduped].slice(0, 20);
              });
              if (notification.eventType === 'intervention_created') {
                void queryClient.invalidateQueries({ queryKey: ['interventions'] });
                void queryClient.invalidateQueries({ queryKey: ['recent-interventions'] });
                // A follow-up mail can start a new response round: the answer card and the
                // pending list must drop the previous round's answer.
                void queryClient.invalidateQueries({ queryKey: alarmResponseKeys.all });
              } else if (
                notification.eventType === 'internship_request_created' ||
                notification.eventType === 'internship_request_completed' ||
                notification.eventType === 'internship_request_rejected'
              ) {
                void queryClient.invalidateQueries({ queryKey: ['internship-requests'] });
              } else if (notification.eventType === 'member_internship_assigned') {
                void queryClient.invalidateQueries({ queryKey: ['my-active-member-internships'] });
              }

              if (soundEnabled) {
                playNotificationSound();
              }

              if (vibrationEnabled && 'vibrate' in navigator) {
                navigator.vibrate([140, 60, 140]);
              }
            },
            onError: (error) => {
              console.warn('Failed to parse live notification', error);
            },
          },
          controller.signal
        );
        retryDelayMs = 2000;
        consecutiveFailures = 0;
      } catch (error) {
        if (controller.signal.aborted) return;
        const isAbortError =
          error instanceof DOMException && error.name === 'AbortError';
        const isTransientNetworkError =
          error instanceof TypeError &&
          String(error.message).toLowerCase().includes('networkerror');
        if (!isAbortError) {
          consecutiveFailures += 1;
          // Keep normal transient reconnects quiet in dev.
          if (!isTransientNetworkError || consecutiveFailures >= 5) {
            console.warn(
              'Live notification stream reconnect issue (will retry)',
              error
            );
          }
        }
      } finally {
        if (!controller.signal.aborted) {
          retryTimer = setTimeout(connect, retryDelayMs);
          retryDelayMs = Math.min(retryDelayMs * 2, 15000);
        }
      }
    };

    void connect();

    return () => {
      controller.abort();
      if (retryTimer) clearTimeout(retryTimer);
    };
  }, [
    canReceiveLiveNotifications,
    queryClient,
    soundEnabled,
    vibrationEnabled,
  ]);

  const markNotificationRead = (key: string) => {
    setReadNotificationKeys((prev) => {
      if (prev.has(key)) return prev;
      const next = new Set(prev);
      next.add(key);
      if (readNotificationsStorageKey) {
        localStorage.setItem(readNotificationsStorageKey, JSON.stringify([...next]));
      }
      return next;
    });
  };

  const clearNotifications = () => {
    const keysToHide = notifications.map((item) => liveNotificationKey(item));
    setHiddenNotificationKeys((prev) => {
      const next = new Set(prev);
      keysToHide.forEach((key) => next.add(key));
      return next;
    });
    setReadNotificationKeys((prev) => {
      const next = new Set(prev);
      keysToHide.forEach((key) => next.add(key));
      if (readNotificationsStorageKey) {
        localStorage.setItem(readNotificationsStorageKey, JSON.stringify([...next]));
      }
      return next;
    });
    setLiveStreamNotifications([]);
  };

  return (
    <div className="min-h-screen bg-background">
      <header className="sticky top-0 z-40 flex h-16 items-center gap-4 border-b border-border/70 bg-card/85 px-4 backdrop-blur-xl md:px-6">
        <Sheet open={mobileOpen} onOpenChange={setMobileOpen}>
          <SheetTrigger asChild>
            <Button variant="ghost" size="icon" className="md:hidden -ml-2" aria-label="Menü öffnen">
              <Menu className="h-5 w-5" />
            </Button>
          </SheetTrigger>
          <SheetContent side="left" className="flex w-72 flex-col border-r border-border/80 px-0 pt-6 pb-0">
            <SheetHeader className="shrink-0 px-6 pb-5">
              <SheetTitle>
                <Link
                  to="/"
                  onClick={closeMobile}
                  className="inline-flex rounded-xl focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                >
                  <OscarWordmark />
                </Link>
              </SheetTitle>
            </SheetHeader>
            <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 pb-[calc(1.5rem+env(safe-area-inset-bottom))]">
              <NavLinks onNavigate={closeMobile} user={user} />
            </div>
          </SheetContent>
        </Sheet>

        <Link
          to="/"
          className="hidden rounded-xl transition-opacity hover:opacity-80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring md:inline-flex"
          aria-label="Oscar – Übersicht"
        >
          <OscarWordmark />
        </Link>

        <div className="flex-1" />

        {canReceiveLiveNotifications && (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                className="relative rounded-xl"
                aria-label="Benachrichtigungen"
              >
                <Bell className="h-5 w-5" />
                {unreadCount > 0 && (
                  <span className="absolute -right-1 -top-1 min-w-[1.1rem] rounded-full bg-destructive px-1 text-[10px] font-semibold leading-4 text-destructive-foreground">
                    {unreadCount > 99 ? '99+' : unreadCount}
                  </span>
                )}
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-80 rounded-xl border-border/80 shadow-xl">
              <DropdownMenuLabel className="flex items-center justify-between gap-2">
                <span>Neue Benachrichtigungen</span>
                <div className="flex items-center gap-1">
                  {notifications.length > 0 && (
                    <Button
                      variant="ghost"
                      size="sm"
                      className="h-7 px-2 text-xs"
                      onClick={(event) => {
                        event.preventDefault();
                        clearNotifications();
                      }}
                    >
                      Alles löschen
                    </Button>
                  )}
                </div>
              </DropdownMenuLabel>
              <DropdownMenuSeparator />
              {notifications.length === 0 ? (
                <div className="px-2 py-6 text-center text-sm text-muted-foreground">
                  Keine neuen Benachrichtigungen.
                </div>
              ) : (
                notifications.map((item) => {
                  const key = liveNotificationKey(item);
                  if (item.eventType === 'internship_request_created') {
                    return (
                      <DropdownMenuItem
                        key={key}
                        asChild
                        className="cursor-pointer rounded-lg"
                      >
                        <Link
                          to="/internship/requests/$requestId"
                          params={{ requestId: item.requestId }}
                          onClick={() => markNotificationRead(key)}
                          className="flex flex-col items-start gap-1 py-1"
                        >
                          <span className="text-sm font-medium">
                            Neue Bewertungsanfrage
                          </span>
                          <span className="text-xs text-muted-foreground">
                            {item.traineeName} · {item.internshipName}
                          </span>
                        </Link>
                      </DropdownMenuItem>
                    );
                  }
                  if (item.eventType === 'internship_request_completed') {
                    return (
                      <DropdownMenuItem
                        key={key}
                        asChild
                        className="cursor-pointer rounded-lg"
                      >
                        <Link
                          to="/internship/requests/$requestId"
                          params={{ requestId: item.requestId }}
                          onClick={() => markNotificationRead(key)}
                          className="flex flex-col items-start gap-1 py-1"
                        >
                          <span className="text-sm font-medium">
                            Bewertungsanfrage genehmigt
                          </span>
                          <span className="text-xs text-muted-foreground">
                            {item.preceptorName} · {item.internshipName}
                          </span>
                        </Link>
                      </DropdownMenuItem>
                    );
                  }
                  if (item.eventType === 'internship_request_rejected') {
                    return (
                      <DropdownMenuItem
                        key={key}
                        asChild
                        className="cursor-pointer rounded-lg"
                      >
                        <Link
                          to="/internship/requests/$requestId"
                          params={{ requestId: item.requestId }}
                          onClick={() => markNotificationRead(key)}
                          className="flex flex-col items-start gap-1 py-1"
                        >
                          <span className="text-sm font-medium">
                            Bewertungsanfrage abgelehnt
                          </span>
                          <span className="text-xs text-muted-foreground">
                            {item.preceptorName} · {item.internshipName}
                            {item.rejectionReason ? ` · ${item.rejectionReason}` : ''}
                          </span>
                        </Link>
                      </DropdownMenuItem>
                    );
                  }
                  if (item.eventType === 'member_internship_assigned') {
                    return (
                      <DropdownMenuItem
                        key={key}
                        asChild
                        className="cursor-pointer rounded-lg"
                      >
                        <Link
                          to="/internship/my-internships/$memberInternshipId"
                          params={{ memberInternshipId: item.memberInternshipId }}
                          onClick={() => markNotificationRead(key)}
                          className="flex flex-col items-start gap-1 py-1"
                        >
                          <span className="text-sm font-medium">Praktikum zugewiesen</span>
                          <span className="text-xs text-muted-foreground">
                            {item.internshipName} · {item.preceptorName}
                          </span>
                        </Link>
                      </DropdownMenuItem>
                    );
                  }
                  return (
                    <DropdownMenuItem key={key} asChild className="cursor-pointer rounded-lg">
                      <Link
                        to="/interventionlist/$alarmId"
                        params={{ alarmId: item.alarmId }}
                        onClick={() => markNotificationRead(key)}
                        className="flex flex-col items-start gap-1 py-1"
                      >
                        <span className="text-sm font-medium">
                          Neuer Einsatz: {item.keyword?.trim() || item.incidentNumber}
                        </span>
                        <span className="text-xs text-muted-foreground">
                          {[item.resourceCalled?.trim(), item.incidentNumber]
                            .filter(Boolean)
                            .join(' · ')}
                          {item.alarmDatetime
                            ? ` · ${new Date(item.alarmDatetime).toLocaleString('de-LU')}`
                            : ''}
                        </span>
                      </Link>
                    </DropdownMenuItem>
                  );
                })
              )}
            </DropdownMenuContent>
          </DropdownMenu>
        )}

        {!isLoading && user && (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="sm" className="gap-2.5 -mr-2 rounded-xl h-10 px-3">
                <div className="flex h-8 w-8 shrink-0 items-center justify-center overflow-hidden rounded-full bg-primary/15 text-primary ring-1 ring-primary/20">
                  {headerAvatarUrl ? (
                    <img
                      src={headerAvatarUrl}
                      alt=""
                      className="h-full w-full object-cover"
                    />
                  ) : (
                    <User className="h-4 w-4" />
                  )}
                </div>
                <span className="hidden max-w-[140px] truncate text-sm font-medium sm:inline">
                  {user.name || user.handle}
                </span>
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-64 rounded-xl border-border/80 shadow-xl">
              <DropdownMenuLabel className="font-normal">
                <div className="flex flex-col space-y-1.5">
                  <p className="font-semibold">{user.name || user.handle}</p>
                  <p className="text-xs text-muted-foreground">{user.handle}</p>
                  {user.email && (
                    <p className="text-xs text-muted-foreground truncate">{user.email}</p>
                  )}
                </div>
              </DropdownMenuLabel>
              <DropdownMenuSeparator />
              <DropdownMenuItem asChild className="cursor-pointer rounded-lg">
                <Link to="/user/settings">
                  <Settings className="mr-2 h-4 w-4" />
                  Einstellungen
                </Link>
              </DropdownMenuItem>
              <DropdownMenuItem asChild className="cursor-pointer rounded-lg">
                <a href={SOURCE_CODE_URL} target="_blank" rel="noopener noreferrer">
                  <Code className="mr-2 h-4 w-4" />
                  Quellcode (AGPL-3.0)
                </a>
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem onClick={handleLogout} className="text-destructive focus:text-destructive focus:bg-destructive/20">
                <LogOut className="mr-2 h-4 w-4" />
                Abmelden
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        )}
      </header>

      <div className="flex">
        <aside className="hidden w-64 shrink-0 border-r border-border/70 bg-card/50 md:block">
          <div className="sticky top-16 flex h-[calc(100vh-4rem)] flex-col overflow-y-auto py-6 pl-4 pr-3">
            <NavLinks user={user} />
          </div>
        </aside>

        <main className="flex-1 overflow-auto">
          {demo ? (
            <div className="border-b border-primary/20 bg-primary/10 px-4 py-2 text-center text-xs font-medium text-foreground md:px-8">
              Demo-Instanz — alle Daten werden täglich um {demo.resetsAt} Uhr zurückgesetzt.
            </div>
          ) : null}
          <div className="container max-w-7xl py-8 px-4 md:px-8">{children}</div>
        </main>
      </div>
      {user ? <AlarmResponseOverlay /> : null}
    </div>
  );
}
