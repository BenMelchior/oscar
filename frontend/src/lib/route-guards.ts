import { redirect } from '@tanstack/react-router';
import { fetchMe, validateSession, type User } from '@/lib/auth';

export function userHasAnyPermission(user: User, permissions: string[]): boolean {
  return permissions.some((p) => user.permissions.includes(p));
}

/** Redirect to login when the session marker is missing or /api/auth/me rejects it (F7). */
export async function requireAuthenticated(): Promise<void> {
  const ok = await validateSession();
  if (!ok) {
    throw redirect({ to: '/auth/login' });
  }
}

/** Load the current user and redirect when none of the permissions match (F6). */
export async function requireAnyPermission(permissions: string[]): Promise<User> {
  await requireAuthenticated();
  let user: User;
  try {
    user = await fetchMe();
  } catch {
    throw redirect({ to: '/auth/login' });
  }
  if (!userHasAnyPermission(user, permissions)) {
    throw redirect({ to: '/' });
  }
  return user;
}

/** List or manage users in /admin/users (full list vs. Mitglieder-only activation). */
export const ADMIN_USERS_ACCESS_PERMISSIONS = ['users:read', 'users:activate'] as const;

/** Full user profile edits (name, deactivate, groups, etc.). */
export const ADMIN_USERS_MANAGE_PERMISSIONS = ['users:update'] as const;

/** Subscribe to internal calendars in native calendar apps over CalDAV (/user/caldav). */
export const CALDAV_PERMISSION = 'calendars:caldav';

/** Create/delete calendars and manage group access (/admin/calendars). */
export const CALENDARS_MANAGE_PERMISSION = 'calendars:manage';

/** Manage activity categories (/admin/activity-categories). */
export const ACTIVITY_CATEGORIES_MANAGE_PERMISSION = 'activities:manage_categories';

/** Manage alarm words that request the backup group (/admin/alarm-feedback-rules). */
export const ALARM_FEEDBACK_RULES_MANAGE_PERMISSION = 'alarm_feedback_rules:manage';

/** View roster and manual vehicles (/admin/vehicles). */
export const VEHICLES_READ_PERMISSION = 'vehicles:read';

/** Create, edit and delete manual vehicles (/admin/vehicles). */
export const VEHICLES_MANAGE_PERMISSION = 'vehicles:manage';

/**
 * Also needed to set a vehicle's backup group: members who answer "coming" get alarm detail
 * access, so the backend refuses it without this permission.
 */
export const VEHICLES_ASSIGN_BACKUP_GROUP_PERMISSION = 'alarms:view_details';

export const VEHICLES_ACCESS_PERMISSIONS = [
  VEHICLES_READ_PERMISSION,
  VEHICLES_MANAGE_PERMISSION,
] as const;

/** Any permission that unlocks the Administration section in the nav. */
export const ADMIN_AREA_PERMISSIONS = [
  ...ADMIN_USERS_ACCESS_PERMISSIONS,
  'entities:read',
  'groups:read',
  'roles:read',
  'kiosk_displays:manage',
  CALENDARS_MANAGE_PERMISSION,
  ACTIVITY_CATEGORIES_MANAGE_PERMISSION,
  ALARM_FEEDBACK_RULES_MANAGE_PERMISSION,
  VEHICLES_READ_PERMISSION,
  VEHICLES_MANAGE_PERMISSION,
  'audit_logs:read',
] as const;

/** Praxisbegleiter: full read access to /training (Lehrrettungswache). */
export const INTERNSHIP_PRECEPTOR_PERMISSION = 'internship_preceptor';

/** Schichtbegleiter: Bewertungsanfragen einsehen in der Lehrrettungswache. */
export const INTERNSHIP_SHIFT_COMPANION_PERMISSION = 'internship_shift_companion';

export const TRAINING_INTERNSHIPS_READ_PERMISSIONS = [
  INTERNSHIP_PRECEPTOR_PERMISSION,
  'internships:read',
] as const;

export const TRAINING_MEMBER_INTERNSHIPS_READ_PERMISSIONS = [
  INTERNSHIP_PRECEPTOR_PERMISSION,
  'member_internships:read',
] as const;

export const TRAINING_EVALUATION_POINTS_READ_PERMISSIONS = [
  INTERNSHIP_PRECEPTOR_PERMISSION,
  'evaluation_points:read',
] as const;

export const TRAINING_CATEGORIES_READ_PERMISSIONS = [
  INTERNSHIP_PRECEPTOR_PERMISSION,
  'evaluation_point_categories:read',
] as const;

/** View all internship evaluation requests (Chef d'Unité administratif). */
export const INTERNSHIP_REQUESTS_READ_ALL_PERMISSION = 'internship_requests:read_all';

/** Bewertungsanfragen in der Lehrrettungswache (Praxis- und Schichtbegleiter, Verwaltungsleitung). */
export const TRAINING_EVALUATIONS_READ_PERMISSIONS = [
  INTERNSHIP_PRECEPTOR_PERMISSION,
  INTERNSHIP_SHIFT_COMPANION_PERMISSION,
  INTERNSHIP_REQUESTS_READ_ALL_PERMISSION,
] as const;

/** Any permission that unlocks the Lehrrettungswache section in the nav. */
export const TRAINING_AREA_PERMISSIONS = [
  INTERNSHIP_PRECEPTOR_PERMISSION,
  INTERNSHIP_SHIFT_COMPANION_PERMISSION,
  'internships:read',
  'member_internships:read',
  'evaluation_points:read',
  'evaluation_point_categories:read',
] as const;
