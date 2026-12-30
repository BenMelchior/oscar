import { createRouter, createRoute, redirect } from '@tanstack/react-router';
import { rootRoute } from '@/routes/__root';
import { HomePage } from '@/routes/index';
import { LoginPage } from '@/routes/auth/login';
import { VerifyPage } from '@/routes/auth/verify';
import { ConfirmEmailPage } from '@/routes/auth/confirm-email';
import { PrivacyPage } from '@/routes/datenschutz';
import { RostersPage } from '@/routes/rosters';
import { RosterDetailPage } from '@/routes/rosters/$unitId';
import { ShiftsPage } from '@/routes/shifts';
import { InterventionListPage } from '@/routes/interventionlist';
import { InterventionDetailPage } from '@/routes/interventionlist/$alarmId';
import { AdminUsersPage } from '@/routes/admin/users';
import { AdminUserDetailPage } from '@/routes/admin/users/$userId';
import { AdminEntitiesPage } from '@/routes/admin/entities';
import { AdminEntityDetailPage } from '@/routes/admin/entities/$entityId';
import { AdminGroupsPage } from '@/routes/admin/groups';
import { AdminGroupDetailPage } from '@/routes/admin/groups/$groupId';
import { AdminRolesPage } from '@/routes/admin/roles';
import { AdminRoleDetailPage } from '@/routes/admin/roles/$roleId';
import { AdminAuditPage } from '@/routes/admin/audit';
import { PraktikaPage } from '@/routes/lehrrettungswache/praktika';
import { PraktikumDetailPage } from '@/routes/lehrrettungswache/praktika/$internshipId';
import { BewertungspunktePage } from '@/routes/lehrrettungswache/bewertungspunkte';
import { KategorienPage } from '@/routes/lehrrettungswache/kategorien';
import { MemberInternshipsPage } from '@/routes/lehrrettungswache/member-internships';
import { MemberInternshipDetailPage } from '@/routes/lehrrettungswache/member-internships/$memberInternshipId';
import { TrainingEvaluationsPage } from '@/routes/lehrrettungswache/evaluations';
import { InternshipLayout } from '@/routes/internship/layout';
import { InternshipIndexPage } from '@/routes/internship/index';
import { InternshipNewPage } from '@/routes/internship/new';
import { InternshipRequestsPage } from '@/routes/internship/requests';
import { InternshipNewRequestPage } from '@/routes/internship/new-request';
import { InternshipRequestDetailPage } from '@/routes/internship/request-detail';
import { InternshipMyInternshipDetailPage } from '@/routes/internship/my-internships/$memberInternshipId';
import { UserLayout } from '@/routes/user/layout';
import { UserCalendarPage } from '@/routes/user/calendar';
import { UserCalDavPage } from '@/routes/user/caldav';
import { UserSettingsPage } from '@/routes/user/settings';
import { UserOverviewSettingsPage } from '@/routes/user/settings/overview';
import { UserNotificationSettingsPage } from '@/routes/user/settings/notifications';
import { KioskDisplayPage } from '@/routes/kiosk/$displayId';
import { AdminKioskDisplaysPage } from '@/routes/admin/kiosk-displays/index';
import { AdminKioskDisplayDetailPage } from '@/routes/admin/kiosk-displays/$id';
import { AdminVehiclesPage } from '@/routes/admin/vehicles/index';
import { AdminVehicleDetailPage } from '@/routes/admin/vehicles/$id';
import { AdminCalendarsPage } from '@/routes/admin/calendars/index';
import { CalendarsPage } from '@/routes/calendars/index';
import { ActivitiesPage } from '@/routes/activities/index';
import { NewActivityPage } from '@/routes/activities/new';
import { ActivityDetailPage } from '@/routes/activities/$activityId';
import { ActivityRespondPage } from '@/routes/activities/respond';
import {
  validateActivitiesSearch,
  validateNewActivitySearch,
  validateRespondSearch,
} from '@/lib/activities-search';
import { AdminActivityCategoriesPage } from '@/routes/admin/activity-categories';
import { AdminAlarmFeedbackRulesPage } from '@/routes/admin/alarm-feedback-rules';
import { ACTIVITIES_MANAGE_PERMISSION } from '@/lib/activity-permissions';
import { validateAuditSearch } from '@/lib/audit-search';
import { validateCalendarsSearch } from '@/lib/calendar-dates';
import { validateSession } from '@/lib/auth';
import { ACTIVITY_CATEGORIES_MANAGE_PERMISSION, ADMIN_AREA_PERMISSIONS, ADMIN_USERS_ACCESS_PERMISSIONS, ALARM_FEEDBACK_RULES_MANAGE_PERMISSION, CALDAV_PERMISSION, CALENDARS_MANAGE_PERMISSION, requireAnyPermission, requireAuthenticated, TRAINING_CATEGORIES_READ_PERMISSIONS, TRAINING_EVALUATIONS_READ_PERMISSIONS, TRAINING_EVALUATION_POINTS_READ_PERMISSIONS, TRAINING_INTERNSHIPS_READ_PERMISSIONS, TRAINING_MEMBER_INTERNSHIPS_READ_PERMISSIONS, VEHICLES_ACCESS_PERMISSIONS } from '@/lib/route-guards';

const indexRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/',
  component: HomePage,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

const loginRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/auth/login',
  component: LoginPage,
  beforeLoad: async () => {
    if (await validateSession()) {
      throw redirect({ to: '/' });
    }
  },
});

const privacyRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/datenschutz',
  component: PrivacyPage,
});

const confirmEmailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/auth/confirm-email',
  component: ConfirmEmailPage,
});

const verifyRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/auth/verify',
  component: VerifyPage,
  beforeLoad: async () => {
    if (await validateSession()) {
      throw redirect({ to: '/' });
    }
  },
});

const kioskDisplayRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/kiosk/$displayId',
  validateSearch: (search: Record<string, unknown>) => ({
    token: typeof search.token === 'string' ? search.token : '',
  }),
  component: KioskDisplayPage,
});

const rostersRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/rosters',
  component: RostersPage,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

const rosterUnitRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/rosters/$unitId',
  component: RosterDetailPage,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

const shiftsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/shifts',
  component: ShiftsPage,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

const interventionListRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/interventionlist',
  component: InterventionListPage,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

const interventionDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/interventionlist/$alarmId',
  component: InterventionDetailPage,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

const legacySettingsRedirectRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/settings',
  beforeLoad: async () => {
    await requireAuthenticated();
    throw redirect({ to: '/user/settings' });
  },
});

const userRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/user',
  component: UserLayout,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

const userIndexRoute = createRoute({
  getParentRoute: () => userRoute,
  path: '/',
  beforeLoad: () => {
    throw redirect({ to: '/user/settings' });
  },
});

const userSettingsRoute = createRoute({
  getParentRoute: () => userRoute,
  path: 'settings',
  component: UserSettingsPage,
});

const userOverviewSettingsRoute = createRoute({
  getParentRoute: () => userRoute,
  path: 'settings/overview',
  component: UserOverviewSettingsPage,
});

const userNotificationSettingsRoute = createRoute({
  getParentRoute: () => userRoute,
  path: 'settings/notifications',
  component: UserNotificationSettingsPage,
});

const userCalendarRoute = createRoute({
  getParentRoute: () => userRoute,
  path: 'calendar',
  component: UserCalendarPage,
});

const userCalDavRoute = createRoute({
  getParentRoute: () => userRoute,
  path: 'caldav',
  component: UserCalDavPage,
  beforeLoad: async () => {
    await requireAnyPermission([CALDAV_PERMISSION]);
  },
});

const internshipRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/internship',
  component: InternshipLayout,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

const internshipIndexRoute = createRoute({
  getParentRoute: () => internshipRoute,
  path: '/',
  component: InternshipIndexPage,
});

const internshipNewRoute = createRoute({
  getParentRoute: () => internshipRoute,
  path: 'new',
  validateSearch: (search: Record<string, unknown>) => ({
    memberInternshipId:
      typeof search.memberInternshipId === 'string' ? search.memberInternshipId : '',
  }),
  component: InternshipNewPage,
});

const internshipRequestsRoute = createRoute({
  getParentRoute: () => internshipRoute,
  path: 'requests',
  validateSearch: (search: Record<string, unknown>) => ({
    memberInternshipId:
      typeof search.memberInternshipId === 'string' ? search.memberInternshipId : '',
    status: typeof search.status === 'string' ? search.status : '',
  }),
  component: InternshipRequestsPage,
});

const internshipPendingRoute = createRoute({
  getParentRoute: () => internshipRoute,
  path: 'pending',
  beforeLoad: () => {
    throw redirect({ to: '/internship/requests', search: { status: 'pending' } });
  },
});

const internshipApprovedRoute = createRoute({
  getParentRoute: () => internshipRoute,
  path: 'approved',
  beforeLoad: () => {
    throw redirect({ to: '/internship/requests', search: { status: 'completed' } });
  },
});

const internshipNewRequestRoute = createRoute({
  getParentRoute: () => internshipRoute,
  path: 'new-request',
  validateSearch: (search: Record<string, unknown>) => ({
    shiftIds: typeof search.shiftIds === 'string' ? search.shiftIds : '',
    memberInternshipId:
      typeof search.memberInternshipId === 'string' ? search.memberInternshipId : '',
  }),
  component: InternshipNewRequestPage,
});

const internshipRequestDetailRoute = createRoute({
  getParentRoute: () => internshipRoute,
  path: 'requests/$requestId',
  component: InternshipRequestDetailPage,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

const internshipMyInternshipDetailRoute = createRoute({
  getParentRoute: () => internshipRoute,
  path: 'my-internships/$memberInternshipId',
  component: InternshipMyInternshipDetailPage,
});

const adminIndexRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin',
  beforeLoad: async () => {
    const user = await requireAnyPermission([...ADMIN_AREA_PERMISSIONS]);
    if (
      user.permissions.includes('users:read') ||
      user.permissions.includes('users:activate')
    ) {
      throw redirect({ to: '/admin/users' });
    }
    if (user.permissions.includes('entities:read')) {
      throw redirect({ to: '/admin/entities' });
    }
    if (user.permissions.includes('groups:read')) {
      throw redirect({ to: '/admin/groups' });
    }
    if (user.permissions.includes('roles:read')) {
      throw redirect({ to: '/admin/roles' });
    }
    if (user.permissions.includes('kiosk_displays:manage')) {
      throw redirect({ to: '/admin/kiosk-displays' });
    }
    if (user.permissions.includes(CALENDARS_MANAGE_PERMISSION)) {
      throw redirect({ to: '/admin/calendars' });
    }
    if (user.permissions.includes(ACTIVITY_CATEGORIES_MANAGE_PERMISSION)) {
      throw redirect({ to: '/admin/activity-categories' });
    }
    if (user.permissions.includes(ALARM_FEEDBACK_RULES_MANAGE_PERMISSION)) {
      throw redirect({ to: '/admin/alarm-feedback-rules' });
    }
    if (VEHICLES_ACCESS_PERMISSIONS.some((p) => user.permissions.includes(p))) {
      throw redirect({ to: '/admin/vehicles' });
    }
    if (user.permissions.includes('audit_logs:read')) {
      throw redirect({ to: '/admin/audit' });
    }
    throw redirect({ to: '/' });
  },
});

const adminUsersRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/users',
  component: AdminUsersPage,
  beforeLoad: async () => {
    await requireAnyPermission([...ADMIN_USERS_ACCESS_PERMISSIONS]);
  },
});

const adminUserDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/users/$userId',
  component: AdminUserDetailPage,
  beforeLoad: async () => {
    await requireAnyPermission([...ADMIN_USERS_ACCESS_PERMISSIONS]);
  },
});

const adminEntitiesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/entities',
  component: AdminEntitiesPage,
  beforeLoad: async () => {
    await requireAnyPermission(['entities:read']);
  },
});

const adminEntityDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/entities/$entityId',
  component: AdminEntityDetailPage,
  beforeLoad: async () => {
    await requireAnyPermission(['entities:read']);
  },
});

const adminGroupsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/groups',
  component: AdminGroupsPage,
  beforeLoad: async () => {
    await requireAnyPermission(['groups:read']);
  },
});

const adminGroupDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/groups/$groupId',
  component: AdminGroupDetailPage,
  beforeLoad: async () => {
    await requireAnyPermission(['groups:read']);
  },
});

const adminRolesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/roles',
  component: AdminRolesPage,
  beforeLoad: async () => {
    await requireAnyPermission(['roles:read']);
  },
});

const adminRoleDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/roles/$roleId',
  component: AdminRoleDetailPage,
  beforeLoad: async () => {
    await requireAnyPermission(['roles:read']);
  },
});

const adminAuditRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/audit',
  component: AdminAuditPage,
  validateSearch: validateAuditSearch,
  beforeLoad: async () => {
    await requireAnyPermission(['audit_logs:read']);
  },
});

const adminKioskDisplaysRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/kiosk-displays',
  component: AdminKioskDisplaysPage,
  beforeLoad: async () => {
    await requireAnyPermission(['kiosk_displays:manage']);
  },
});

const adminKioskDisplayDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/kiosk-displays/$id',
  component: AdminKioskDisplayDetailPage,
  beforeLoad: async () => {
    await requireAnyPermission(['kiosk_displays:manage']);
  },
});

const adminVehiclesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/vehicles',
  component: AdminVehiclesPage,
  beforeLoad: async () => {
    await requireAnyPermission([...VEHICLES_ACCESS_PERMISSIONS]);
  },
});

const adminVehicleDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/vehicles/$id',
  component: AdminVehicleDetailPage,
  beforeLoad: async () => {
    await requireAnyPermission([...VEHICLES_ACCESS_PERMISSIONS]);
  },
});

// Kiosk calendars merged into /admin/calendars; keep old bookmarks working.
const adminKioskCalendarsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/kiosk-calendars',
  beforeLoad: () => {
    throw redirect({ to: '/admin/calendars' });
  },
});

const adminCalendarsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/calendars',
  component: AdminCalendarsPage,
  beforeLoad: async () => {
    await requireAnyPermission([CALENDARS_MANAGE_PERMISSION]);
  },
});

// Visible to every signed-in user; the API only returns calendars their groups may access.
const calendarsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/calendars',
  component: CalendarsPage,
  validateSearch: validateCalendarsSearch,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

// Activities: visible to every signed-in user; the API scopes the list to the caller's groups.
const activitiesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/activities',
  component: ActivitiesPage,
  validateSearch: validateActivitiesSearch,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

const newActivityRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/activities/new',
  component: NewActivityPage,
  validateSearch: validateNewActivitySearch,
  beforeLoad: async () => {
    await requireAnyPermission([ACTIVITIES_MANAGE_PERMISSION]);
  },
});

// One-click survey answer from a mail link: no guard, the token alone identifies the member.
const activityRespondRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/activities/respond',
  component: ActivityRespondPage,
  validateSearch: validateRespondSearch,
});

const activityDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/activities/$activityId',
  component: ActivityDetailPage,
  beforeLoad: async () => {
    await requireAuthenticated();
  },
});

const adminActivityCategoriesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/activity-categories',
  component: AdminActivityCategoriesPage,
  beforeLoad: async () => {
    await requireAnyPermission([ACTIVITY_CATEGORIES_MANAGE_PERMISSION]);
  },
});

const adminAlarmFeedbackRulesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/admin/alarm-feedback-rules',
  component: AdminAlarmFeedbackRulesPage,
  beforeLoad: async () => {
    await requireAnyPermission([ALARM_FEEDBACK_RULES_MANAGE_PERMISSION]);
  },
});

const trainingEvaluationsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/training/evaluations',
  component: TrainingEvaluationsPage,
  validateSearch: (search: Record<string, unknown>) => ({
    internshipId: typeof search.internshipId === 'string' ? search.internshipId : '',
    preceptorId: typeof search.preceptorId === 'string' ? search.preceptorId : '',
    status: typeof search.status === 'string' ? search.status : '',
  }),
  beforeLoad: async () => {
    await requireAnyPermission([...TRAINING_EVALUATIONS_READ_PERMISSIONS]);
  },
});

const praktikaRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/training/internships',
  component: PraktikaPage,
  beforeLoad: async () => {
    await requireAnyPermission([...TRAINING_INTERNSHIPS_READ_PERMISSIONS]);
  },
});

const memberInternshipsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/training/member-internships',
  component: MemberInternshipsPage,
  validateSearch: (search: Record<string, unknown>) => ({
    status:
      typeof search.status === 'string' &&
      (search.status === 'active' ||
        search.status === 'completed' ||
        search.status === 'cancelled' ||
        search.status === 'all')
        ? search.status
        : 'active',
    memberId: typeof search.memberId === 'string' ? search.memberId : '',
    internshipId: typeof search.internshipId === 'string' ? search.internshipId : '',
    preceptorId: typeof search.preceptorId === 'string' ? search.preceptorId : '',
  }),
  beforeLoad: async () => {
    await requireAnyPermission([...TRAINING_MEMBER_INTERNSHIPS_READ_PERMISSIONS]);
  },
});

const memberInternshipDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/training/member-internships/$memberInternshipId',
  component: MemberInternshipDetailPage,
  beforeLoad: async () => {
    await requireAnyPermission([...TRAINING_MEMBER_INTERNSHIPS_READ_PERMISSIONS]);
  },
});

const bewertungspunkteRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/training/evaluation-points',
  component: BewertungspunktePage,
  beforeLoad: async () => {
    await requireAnyPermission([...TRAINING_EVALUATION_POINTS_READ_PERMISSIONS]);
  },
});
const praktikumDetailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/training/internships/$internshipId',
  component: PraktikumDetailPage,
  beforeLoad: async () => {
    await requireAnyPermission([...TRAINING_INTERNSHIPS_READ_PERMISSIONS]);
  },
});
const kategorienRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/training/categories',
  component: KategorienPage,
  beforeLoad: async () => {
    await requireAnyPermission([...TRAINING_CATEGORIES_READ_PERMISSIONS]);
  },
});
const routeTree = rootRoute.addChildren([
  indexRoute,
  loginRoute,
  verifyRoute,
  confirmEmailRoute,
  privacyRoute,
  kioskDisplayRoute,
  rosterUnitRoute,
  rostersRoute,
  shiftsRoute,
  interventionListRoute,
  interventionDetailRoute,
  legacySettingsRedirectRoute,
  userRoute.addChildren([
    userIndexRoute,
    userSettingsRoute,
    userOverviewSettingsRoute,
    userNotificationSettingsRoute,
    userCalendarRoute,
    userCalDavRoute,
  ]),
  internshipRoute.addChildren([
    internshipIndexRoute,
    internshipNewRoute,
    internshipRequestsRoute,
    internshipPendingRoute,
    internshipApprovedRoute,
    internshipNewRequestRoute,
    internshipRequestDetailRoute,
    internshipMyInternshipDetailRoute,
  ]),
  adminIndexRoute,
  adminUsersRoute,
  adminUserDetailRoute,
  adminEntitiesRoute,
  adminEntityDetailRoute,
  adminGroupsRoute,
  adminGroupDetailRoute,
  adminRolesRoute,
  adminRoleDetailRoute,
  adminAuditRoute,
  adminKioskDisplaysRoute,
  adminKioskDisplayDetailRoute,
  adminKioskCalendarsRoute,
  adminVehiclesRoute,
  adminVehicleDetailRoute,
  adminCalendarsRoute,
  adminActivityCategoriesRoute,
  adminAlarmFeedbackRulesRoute,
  calendarsRoute,
  activitiesRoute,
  newActivityRoute,
  activityRespondRoute,
  activityDetailRoute,
  trainingEvaluationsRoute,
  praktikaRoute,
  memberInternshipsRoute,
  memberInternshipDetailRoute,
  praktikumDetailRoute,
  bewertungspunkteRoute,
  kategorienRoute,
]);

export const router = createRouter({ routeTree });
