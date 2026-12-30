import type { AuditLogQuery } from '@/lib/admin-api';

/** URL search params of `/admin/audit`. Every field optional; absent = no filter. */
export interface AuditSearch {
  /** A user id, or `system` for entries without a user. */
  user?: string;
  action?: string;
  resourceType?: string;
  resourceId?: string;
  ip?: string;
  q?: string;
  /** Local calendar days, `YYYY-MM-DD`, both inclusive. */
  from?: string;
  to?: string;
  page?: number;
  pageSize?: number;
}

export const AUDIT_PAGE_SIZES = [25, 50, 100, 200] as const;
export const AUDIT_DEFAULT_PAGE_SIZE = 50;

const DATE_KEY = /^\d{4}-\d{2}-\d{2}$/;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

function optionalString(value: unknown): string | undefined {
  return typeof value === 'string' && value.trim() !== '' ? value.trim() : undefined;
}

export function validateAuditSearch(search: Record<string, unknown>): AuditSearch {
  const user = optionalString(search.user);
  const resourceId = optionalString(search.resourceId);
  const from = optionalString(search.from);
  const to = optionalString(search.to);
  const page = Number(search.page);
  const pageSize = Number(search.pageSize);
  return {
    user: user === 'system' || (user && UUID.test(user)) ? user : undefined,
    action: optionalString(search.action),
    resourceType: optionalString(search.resourceType),
    // The API rejects a malformed UUID, so drop it here instead of failing the whole page.
    resourceId: resourceId && UUID.test(resourceId) ? resourceId : undefined,
    ip: optionalString(search.ip),
    q: optionalString(search.q),
    from: from && DATE_KEY.test(from) ? from : undefined,
    to: to && DATE_KEY.test(to) ? to : undefined,
    page: Number.isInteger(page) && page > 1 ? page : undefined,
    pageSize: (AUDIT_PAGE_SIZES as readonly number[]).includes(pageSize) ? pageSize : undefined,
  };
}

function localDayBoundary(dateKey: string, endOfDay: boolean): string {
  const [y, m, d] = dateKey.split('-').map(Number);
  const date = endOfDay ? new Date(y, m - 1, d, 23, 59, 59, 999) : new Date(y, m - 1, d);
  return date.toISOString();
}

/** API filters for a search; pass `paged: false` for the export. */
export function auditSearchToQuery(search: AuditSearch, paged = true): AuditLogQuery {
  const pageSize = search.pageSize ?? AUDIT_DEFAULT_PAGE_SIZE;
  return {
    userId: search.user && search.user !== 'system' ? search.user : undefined,
    systemOnly: search.user === 'system' || undefined,
    action: search.action,
    resourceType: search.resourceType,
    resourceId: search.resourceId,
    ipAddress: search.ip,
    search: search.q,
    from: search.from ? localDayBoundary(search.from, false) : undefined,
    to: search.to ? localDayBoundary(search.to, true) : undefined,
    limit: paged ? pageSize : undefined,
    offset: paged ? ((search.page ?? 1) - 1) * pageSize : undefined,
  };
}

/** Filters that are set (paging excluded), to show the reset button and the active count. */
export function activeAuditFilterCount(search: AuditSearch): number {
  return [
    search.user,
    search.action,
    search.resourceType,
    search.resourceId,
    search.ip,
    search.q,
    search.from,
    search.to,
  ].filter(Boolean).length;
}

export function toDateKey(date: Date): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, '0');
  const d = String(date.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}
