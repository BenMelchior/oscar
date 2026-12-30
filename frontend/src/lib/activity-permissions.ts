/**
 * Activity permissions. `activities:manage` is global (every group); plain members only see
 * activities of groups they belong to and their own state.
 */
export const ACTIVITIES_MANAGE_PERMISSION = 'activities:manage';
export const ACTIVITIES_VIEW_ALL_PERMISSION = 'activities:view_all';
export const ACTIVITIES_MANAGE_CATEGORIES_PERMISSION = 'activities:manage_categories';

export function canManageActivities(permissions: string[] | undefined | null): boolean {
  if (!permissions) return false;
  return permissions.includes(ACTIVITIES_MANAGE_PERMISSION);
}

export function canViewAllActivities(permissions: string[] | undefined | null): boolean {
  if (!permissions) return false;
  return (
    permissions.includes(ACTIVITIES_VIEW_ALL_PERMISSION) ||
    permissions.includes(ACTIVITIES_MANAGE_PERMISSION)
  );
}

export function canManageActivityCategories(permissions: string[] | undefined | null): boolean {
  if (!permissions) return false;
  return permissions.includes(ACTIVITIES_MANAGE_CATEGORIES_PERMISSION);
}
