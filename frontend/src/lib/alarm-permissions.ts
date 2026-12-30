export function canViewAlarms(permissions: string[] | undefined | null): boolean {
  if (!permissions) return false;
  return (
    permissions.includes('alarms:see_own') ||
    permissions.includes('alarms:see_all')
  );
}

export function canViewAlarmDetails(permissions: string[] | undefined | null): boolean {
  if (!permissions) return false;
  return permissions.includes('alarms:view_details');
}

/**
 * Whether a list/recent row links to the detail page: `alarms:view_details`, or the backend's
 * per-alarm `canViewDetails` (the caller answered "coming" / "coming later" in the current
 * response round).
 */
export function canOpenIntervention(
  permissions: string[] | undefined | null,
  item: { canViewDetails?: boolean },
): boolean {
  return canViewAlarmDetails(permissions) || item.canViewDetails === true;
}
