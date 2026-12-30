import { authFetch } from '@/lib/auth';
import type {
  MemberInternshipEvaluationFeedbackItem,
  MemberInternshipEvaluationStats,
} from '@/lib/api';
import { demoGuardMessage } from '@/lib/instance';

export interface UserListItem {
  id: string;
  firstname: string | null;
  name: string | null;
  email: string | null;
  handle: string;
  displayName: string;
  isActive: boolean;
  roles: string[];
  entityNames: string[];
  groupNames: string[];
  createdAt: string;
}

export interface EntityListItem {
  id: string;
  name: string;
  isPrimary: boolean;
  userCount: number;
  createdAt: string;
}

export interface GroupListItem {
  id: string;
  parentId: string | null;
  parentName: string | null;
  name: string;
  description: string | null;
  isSystem: boolean;
  roles: string[];
  userCount: number;
  childCount: number;
  createdAt: string;
}

export interface RoleListItem {
  id: string;
  name: string;
  description: string | null;
  isSystem: boolean;
  permissions: string[];
  /** Groups that have this role via group_roles */
  groupCount: number;
}

export interface AuditLogListItem {
  id: string;
  userId: string | null;
  userHandle: string | null;
  userDisplayName: string | null;
  action: string;
  resourceType: string | null;
  resourceId: string | null;
  details: Record<string, unknown> | null;
  ipAddress: string | null;
  createdAt: string;
}

export interface AuditLogListResponse {
  items: AuditLogListItem[];
  total: number;
  limit: number;
  offset: number;
}

async function adminFetch(path: string, init?: RequestInit) {
  const res = await authFetch(`/api/admin${path}`, {
    ...init,
    headers: {
      'Content-Type': 'application/json',
      ...init?.headers,
    },
  });
  if (!res.ok) {
    if (res.status === 403) throw new Error((await demoGuardMessage(res)) ?? 'Permission denied');
    if (res.status === 401) throw new Error('Session expired');
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error((err as { error?: string }).error ?? 'Request failed');
  }
  return res;
}

export type AuditLogQuery = {
  userId?: string;
  /** Only entries without a user (system events). */
  systemOnly?: boolean;
  action?: string;
  resourceType?: string;
  resourceId?: string;
  /** Prefix match, e.g. `192.168.` */
  ipAddress?: string;
  /** Free text over action, resource, details, IP and user. */
  search?: string;
  /** ISO 8601 timestamps. */
  from?: string;
  to?: string;
  limit?: number;
  offset?: number;
};

export interface AuditLogFacetValue {
  value: string;
  count: number;
}

export interface AuditLogFacetUser {
  id: string;
  handle: string | null;
  displayName: string | null;
  count: number;
}

export interface AuditLogFacets {
  actions: AuditLogFacetValue[];
  resourceTypes: AuditLogFacetValue[];
  users: AuditLogFacetUser[];
  systemCount: number;
}

function toAuditLogListResponse(data: Record<string, unknown>): AuditLogListResponse {
  const items = ((data.items as Record<string, unknown>[] | undefined) ?? []).map((item) => ({
    id: item.id as string,
    userId: (item.userId as string) ?? null,
    userHandle: (item.userHandle as string) ?? null,
    userDisplayName: (item.userDisplayName as string) ?? null,
    action: item.action as string,
    resourceType: (item.resourceType as string) ?? null,
    resourceId: (item.resourceId as string) ?? null,
    details: (item.details as Record<string, unknown>) ?? null,
    ipAddress: (item.ipAddress as string) ?? null,
    createdAt: item.createdAt as string,
  }));

  return {
    items,
    total: (data.total as number) ?? 0,
    limit: (data.limit as number) ?? items.length,
    offset: (data.offset as number) ?? 0,
  };
}

function buildAuditLogQuery(query?: AuditLogQuery): string {
  const params = new URLSearchParams();
  if (!query) return '';
  if (query.userId) params.set('userId', query.userId);
  if (query.systemOnly) params.set('systemOnly', 'true');
  if (query.action) params.set('action', query.action);
  if (query.resourceType) params.set('resourceType', query.resourceType);
  if (query.resourceId) params.set('resourceId', query.resourceId);
  if (query.ipAddress) params.set('ipAddress', query.ipAddress);
  if (query.search) params.set('search', query.search);
  if (query.from) params.set('from', query.from);
  if (query.to) params.set('to', query.to);
  if (query.limit !== undefined) params.set('limit', String(query.limit));
  if (query.offset !== undefined) params.set('offset', String(query.offset));
  const encoded = params.toString();
  return encoded ? `?${encoded}` : '';
}

export async function fetchAuditLogs(query?: AuditLogQuery): Promise<AuditLogListResponse> {
  const res = await adminFetch(`/audit-logs${buildAuditLogQuery(query)}`);
  const data = (await res.json()) as Record<string, unknown>;
  return toAuditLogListResponse(data);
}

export async function fetchAuditLogFacets(): Promise<AuditLogFacets> {
  const res = await adminFetch('/audit-logs/facets');
  return (await res.json()) as AuditLogFacets;
}

/** CSV of every entry matching `query` (limit/offset ignored); `truncated` when the server cap hit. */
export async function exportAuditLogsCsv(
  query: AuditLogQuery
): Promise<{ blob: Blob; filename: string; truncated: boolean }> {
  const filters = { ...query, limit: undefined, offset: undefined };
  const res = await adminFetch(`/audit-logs/export${buildAuditLogQuery(filters)}`);
  const disposition = res.headers.get('Content-Disposition') ?? '';
  const filename = /filename="([^"]+)"/.exec(disposition)?.[1] ?? 'oscar-audit.csv';
  return {
    blob: await res.blob(),
    filename,
    truncated: res.headers.get('X-Export-Truncated') === 'true',
  };
}

export async function fetchUserAuditLogs(
  userId: string,
  query?: AuditLogQuery
): Promise<AuditLogListResponse> {
  const res = await adminFetch(`/users/${userId}/audit-logs${buildAuditLogQuery(query)}`);
  const data = (await res.json()) as Record<string, unknown>;
  return toAuditLogListResponse(data);
}

export async function createAdminUser(data: {
  firstname: string | null;
  name: string | null;
  email: string;
  handle: string;
}): Promise<UserListItem> {
  const res = await adminFetch('/users', {
    method: 'POST',
    body: JSON.stringify(data),
  });
  const u = (await res.json()) as Record<string, unknown>;
  return {
    id: u.id as string,
    firstname: (u.firstname as string) ?? null,
    name: (u.name as string) ?? null,
    email: (u.email as string) ?? null,
    handle: u.handle as string,
    displayName: (u.name as string) ?? (u.handle as string),
    isActive: (u.isActive as boolean) ?? false,
    roles: (u.roles as string[]) ?? [],
    entityNames: (u.entityNames as string[]) ?? [],
    groupNames: [],
    createdAt: new Date().toISOString(),
  };
}

export async function fetchUsers(): Promise<UserListItem[]> {
  const res = await adminFetch('/users');
  const data = (await res.json()) as Record<string, unknown>[];
  return data.map((u) => ({
    id: u.id as string,
    firstname: (u.firstname as string) ?? null,
    name: (u.name as string) ?? null,
    email: (u.email as string) ?? null,
    handle: u.handle as string,
    displayName: u.displayName as string,
    isActive: u.isActive as boolean,
    roles: (u.roles as string[]) ?? [],
    entityNames: (u.entityNames as string[]) ?? [],
    groupNames: (u.groupNames as string[]) ?? [],
    createdAt: u.createdAt as string,
  }));
}

/**
 * Erase a person's data on their request (`users:delete`). The account becomes an anonymous
 * placeholder; this cannot be undone.
 */
export async function deleteUser(userId: string): Promise<void> {
  await adminFetch(`/users/${userId}`, { method: 'DELETE' });
}

export async function updateUser(
  userId: string,
  data: {
    firstname?: string;
    name?: string;
    email?: string | null;
    isActive?: boolean;
    deactivationReasonPreset?: string;
    deactivationReason?: string;
  }
): Promise<UserListItem> {
  const res = await adminFetch(`/users/${userId}`, {
    method: 'PATCH',
    body: JSON.stringify(data),
  });
  const u = (await res.json()) as Record<string, unknown>;
  return {
    id: u.id as string,
    firstname: (u.firstname as string) ?? null,
    name: (u.name as string) ?? null,
    email: (u.email as string) ?? null,
    handle: u.handle as string,
    displayName: (u.displayName as string) ?? (u.name as string),
    isActive: u.isActive as boolean,
    roles: (u.roles as string[]) ?? [],
    entityNames: (u.entityNames as string[]) ?? [],
    groupNames: (u.groupNames as string[]) ?? [],
    createdAt: (u.createdAt as string) ?? new Date().toISOString(),
  };
}

export async function assignGroupRole(groupId: string, role: string): Promise<void> {
  await adminFetch(`/groups/${groupId}/roles`, {
    method: 'POST',
    body: JSON.stringify({ role }),
  });
}

export async function removeGroupRole(groupId: string, role: string): Promise<void> {
  await adminFetch(`/groups/${groupId}/roles/${encodeURIComponent(role)}`, {
    method: 'DELETE',
  });
}

export async function assignUserEntity(userId: string, entityId: string): Promise<void> {
  await adminFetch(`/users/${userId}/entities`, {
    method: 'POST',
    body: JSON.stringify({ entity_id: entityId }),
  });
}

export async function removeUserEntity(userId: string, entityId: string): Promise<void> {
  await adminFetch(`/users/${userId}/entities/${entityId}`, {
    method: 'DELETE',
  });
}

export async function fetchEntities(): Promise<EntityListItem[]> {
  const res = await adminFetch('/entities');
  const data = (await res.json()) as Record<string, unknown>[];
  return data.map((e) => ({
    id: e.id as string,
    name: e.name as string,
    isPrimary: (e.isPrimary as boolean) ?? false,
    userCount: (e.userCount as number) ?? 0,
    createdAt: e.createdAt as string,
  }));
}

// ---- Vehicles ----
// Every `units` row. Roster vehicles come from the export and are read-only; manual ones are
// created here for cars the export never carries (PATCH / DELETE answer 409 for roster ones).

export type VehicleSource = 'roster' | 'manual';

export interface Vehicle {
  id: string;
  /** Unit name, matched against an alarm's called resource. */
  name: string;
  source: VehicleSource;
  vehicleName: string | null;
  vehicleRegistration: string | null;
  vehiclePortalName: string | null;
  vehicleType: string | null;
  entityId: string | null;
  entityName: string | null;
  backupGroupId: string | null;
  backupGroupName: string | null;
}

export interface VehicleDetail extends Vehicle {
  /** `units.roster_type` from the export. */
  unitType: string | null;
  /** Roster vehicles only; always null for manual ones. */
  optionalGroupId: string | null;
  optionalGroupName: string | null;
  /** Roster vehicles only. */
  useBackupWhen: string[] | null;
  shiftCount: number;
  interventionCount: number;
  lastInterventionAt: string | null;
  createdAt: string;
  updatedAt: string;
}

/** POST body; PATCH takes the same fields, all optional (absent = unchanged, null = clear). */
export interface VehicleInput {
  name: string;
  vehicleName?: string | null;
  vehicleRegistration?: string | null;
  vehiclePortalName?: string | null;
  vehicleType?: string | null;
  entityId?: string | null;
  backupGroupId?: string | null;
}

export const vehicleKeys = {
  all: ['admin', 'vehicles'] as const,
  detail: (id: string) => ['admin', 'vehicles', id] as const,
};

export async function fetchVehicles(): Promise<Vehicle[]> {
  const res = await adminFetch('/vehicles');
  return (await res.json()) as Vehicle[];
}

export async function fetchVehicle(id: string): Promise<VehicleDetail> {
  const res = await adminFetch(`/vehicles/${id}`);
  return (await res.json()) as VehicleDetail;
}

export async function createVehicle(input: VehicleInput): Promise<VehicleDetail> {
  const res = await adminFetch('/vehicles', {
    method: 'POST',
    body: JSON.stringify(input),
  });
  return (await res.json()) as VehicleDetail;
}

export async function updateVehicle(
  id: string,
  input: Partial<VehicleInput>,
): Promise<VehicleDetail> {
  const res = await adminFetch(`/vehicles/${id}`, {
    method: 'PATCH',
    body: JSON.stringify(input),
  });
  return (await res.json()) as VehicleDetail;
}

export async function deleteVehicle(id: string): Promise<void> {
  await adminFetch(`/vehicles/${id}`, { method: 'DELETE' });
}

export async function setPrimaryEntity(entityId: string): Promise<void> {
  await adminFetch(`/entities/${entityId}/primary`, { method: 'POST' });
}

export async function updateEntity(entityId: string, name: string): Promise<EntityListItem> {
  const res = await adminFetch(`/entities/${entityId}`, {
    method: 'PATCH',
    body: JSON.stringify({ name }),
  });
  const e = (await res.json()) as Record<string, unknown>;
  return {
    id: e.id as string,
    name: e.name as string,
    isPrimary: (e.isPrimary as boolean) ?? false,
    userCount: 0,
    createdAt: e.createdAt as string,
  };
}

export async function deleteEntity(entityId: string): Promise<void> {
  await adminFetch(`/entities/${entityId}`, { method: 'DELETE' });
}

export async function fetchEntityUsers(entityId: string): Promise<UserListItem[]> {
  const res = await adminFetch(`/entities/${entityId}/users`);
  const data = (await res.json()) as Record<string, unknown>[];
  return data.map((u) => ({
    id: u.id as string,
    firstname: (u.firstname as string) ?? null,
    name: (u.name as string) ?? null,
    email: (u.email as string) ?? null,
    handle: u.handle as string,
    displayName: u.displayName as string,
    isActive: u.isActive as boolean,
    roles: (u.roles as string[]) ?? [],
    entityNames: (u.entityNames as string[]) ?? [],
    groupNames: (u.groupNames as string[]) ?? [],
    createdAt: u.createdAt as string,
  }));
}

export async function addEntityUser(entityId: string, userId: string): Promise<void> {
  await adminFetch(`/entities/${entityId}/users`, {
    method: 'POST',
    body: JSON.stringify({ user_id: userId }),
  });
}

export async function removeEntityUser(entityId: string, userId: string): Promise<void> {
  await adminFetch(`/entities/${entityId}/users/${userId}`, { method: 'DELETE' });
}

export async function fetchGroups(): Promise<GroupListItem[]> {
  const res = await adminFetch('/groups');
  const data = (await res.json()) as Record<string, unknown>[];
  return data.map((g) => ({
    id: g.id as string,
    parentId: (g.parentId as string) ?? null,
    parentName: (g.parentName as string) ?? null,
    name: g.name as string,
    description: (g.description as string) ?? null,
    isSystem: (g.isSystem as boolean) ?? false,
    roles: (g.roles as string[]) ?? [],
    userCount: (g.userCount as number) ?? 0,
    childCount: (g.childCount as number) ?? 0,
    createdAt: g.createdAt as string,
  }));
}

export async function createGroup(
  name: string,
  description?: string,
  parentId?: string | null
): Promise<GroupListItem> {
  const body: Record<string, unknown> = { name, description: description || null };
  if (parentId !== undefined) body.parentId = parentId;
  const res = await adminFetch('/groups', {
    method: 'POST',
    body: JSON.stringify(body),
  });
  const g = (await res.json()) as Record<string, unknown>;
  return {
    id: g.id as string,
    parentId: (g.parentId as string) ?? null,
    parentName: (g.parentName as string) ?? null,
    name: g.name as string,
    description: (g.description as string) ?? null,
    isSystem: (g.isSystem as boolean) ?? false,
    roles: (g.roles as string[]) ?? [],
    userCount: (g.userCount as number) ?? 0,
    childCount: (g.childCount as number) ?? 0,
    createdAt: g.createdAt as string,
  };
}

export async function updateGroup(
  groupId: string,
  name: string,
  description?: string,
  parentId?: string | null
): Promise<GroupListItem> {
  const body: Record<string, unknown> = { name, description: description || null };
  if (parentId !== undefined) body.parentId = parentId;
  const res = await adminFetch(`/groups/${groupId}`, {
    method: 'PATCH',
    body: JSON.stringify(body),
  });
  const g = (await res.json()) as Record<string, unknown>;
  return {
    id: g.id as string,
    parentId: (g.parentId as string) ?? null,
    parentName: (g.parentName as string) ?? null,
    name: g.name as string,
    description: (g.description as string) ?? null,
    isSystem: (g.isSystem as boolean) ?? false,
    roles: (g.roles as string[]) ?? [],
    userCount: (g.userCount as number) ?? 0,
    childCount: (g.childCount as number) ?? 0,
    createdAt: g.createdAt as string,
  };
}

export async function deleteGroup(groupId: string): Promise<void> {
  await adminFetch(`/groups/${groupId}`, { method: 'DELETE' });
}

export async function fetchGroupUsers(groupId: string): Promise<UserListItem[]> {
  const res = await adminFetch(`/groups/${groupId}/users`);
  const data = (await res.json()) as Record<string, unknown>[];
  return data.map((u) => ({
    id: u.id as string,
    firstname: (u.firstname as string) ?? null,
    name: (u.name as string) ?? null,
    email: (u.email as string) ?? null,
    handle: u.handle as string,
    displayName: u.displayName as string,
    isActive: u.isActive as boolean,
    roles: (u.roles as string[]) ?? [],
    entityNames: (u.entityNames as string[]) ?? [],
    groupNames: (u.groupNames as string[]) ?? [],
    createdAt: u.createdAt as string,
  }));
}

export async function addGroupUser(groupId: string, userId: string): Promise<void> {
  await adminFetch(`/groups/${groupId}/users`, {
    method: 'POST',
    body: JSON.stringify({ user_id: userId }),
  });
}

export async function removeGroupUser(groupId: string, userId: string): Promise<void> {
  await adminFetch(`/groups/${groupId}/users/${userId}`, { method: 'DELETE' });
}

export interface PermissionListItem {
  id: string;
  name: string;
  description: string | null;
}

export async function fetchPermissions(): Promise<PermissionListItem[]> {
  const res = await adminFetch('/permissions');
  const data = (await res.json()) as Record<string, unknown>[];
  return data.map((p) => ({
    id: p.id as string,
    name: p.name as string,
    description: (p.description as string) ?? null,
  }));
}

export async function fetchRoles(): Promise<RoleListItem[]> {
  const res = await adminFetch('/roles');
  const data = (await res.json()) as Record<string, unknown>[];
  return data.map((r) => ({
    id: r.id as string,
    name: r.name as string,
    description: (r.description as string) ?? null,
    isSystem: r.isSystem as boolean,
    permissions: (r.permissions as string[]) ?? [],
    groupCount: (r.groupCount as number) ?? 0,
  }));
}

export async function createRole(name: string, description?: string): Promise<RoleListItem> {
  const res = await adminFetch('/roles', {
    method: 'POST',
    body: JSON.stringify({ name, description: description || null }),
  });
  const r = (await res.json()) as Record<string, unknown>;
  return {
    id: r.id as string,
    name: r.name as string,
    description: (r.description as string) ?? null,
    isSystem: r.isSystem as boolean,
    permissions: (r.permissions as string[]) ?? [],
    groupCount: (r.groupCount as number) ?? 0,
  };
}

export async function updateRole(
  roleId: string,
  data: { name?: string; description?: string }
): Promise<RoleListItem> {
  const res = await adminFetch(`/roles/${roleId}`, {
    method: 'PATCH',
    body: JSON.stringify(data),
  });
  const r = (await res.json()) as Record<string, unknown>;
  return {
    id: r.id as string,
    name: r.name as string,
    description: (r.description as string) ?? null,
    isSystem: r.isSystem as boolean,
    permissions: (r.permissions as string[]) ?? [],
    groupCount: (r.groupCount as number) ?? 0,
  };
}

export async function deleteRole(roleId: string): Promise<void> {
  await adminFetch(`/roles/${roleId}`, { method: 'DELETE' });
}

export async function addRolePermission(roleId: string, permission: string): Promise<void> {
  await adminFetch(`/roles/${roleId}/permissions`, {
    method: 'POST',
    body: JSON.stringify({ permission }),
  });
}

export async function removeRolePermission(roleId: string, permission: string): Promise<void> {
  await adminFetch(`/roles/${roleId}/permissions`, {
    method: 'DELETE',
    body: JSON.stringify({ permission }),
  });
}

export interface InternshipListItem {
  id: string;
  name: string;
  description: string | null;
  trackStandbyHours: boolean;
  trackIncidents: boolean;
  standbyHours: number | null;
  standbyHoursExtension: number | null;
  incidents: number | null;
  incidentsExtension: number | null;
  createdAt: string;
  activeMemberInternshipCount: number;
}

/** Member internship milestone fields are ISO calendar dates (YYYY-MM-DD), not datetimes. */
export interface MemberInternshipListItem {
  id: string;
  userId: string;
  userHandle: string;
  userDisplayName: string;
  internshipId: string;
  internshipName: string;
  mainPreceptorUserId: string | null;
  mainPreceptorHandle: string | null;
  mainPreceptorDisplayName: string | null;
  startedAt: string;
  completedAt: string | null;
  status: 'active' | 'completed' | 'cancelled';
  createdAt: string;
}

export interface MemberInternshipProlongationItem {
  id: string;
  standbyHours: number;
  incidents: number;
  createdAt: string;
}

/** GET/POST/PATCH single member internship includes prolongation history. */
export type MemberInternshipDetailItem = MemberInternshipListItem & {
  prolongations: MemberInternshipProlongationItem[];
};

export interface EvaluationPointCategoryListItem {
  id: string;
  name: string;
  createdAt: string;
  evaluationPointCount: number;
}

export interface EvaluationPointListItem {
  id: string;
  categoryId: string;
  categoryName: string;
  name: string;
  description: string | null;
  createdAt: string;
  internshipCount: number;
}

export interface InternshipEvaluationPointItem {
  internshipId: string;
  evaluationPointId: string;
  isRequired: boolean;
  requiredEvaluationCount: number | null;
  pointName: string;
  pointDescription: string | null;
  categoryId: string;
  categoryName: string;
}

export async function fetchInternships(): Promise<InternshipListItem[]> {
  const res = await adminFetch('/lehrrettungswache/internships');
  return (await res.json()) as InternshipListItem[];
}

export async function createInternship(
  payload: {
    name: string;
    description?: string | null;
    trackStandbyHours?: boolean;
    trackIncidents?: boolean;
    standbyHours?: number | null;
    standbyHoursExtension?: number | null;
    incidents?: number | null;
    incidentsExtension?: number | null;
  }
): Promise<InternshipListItem> {
  const res = await adminFetch('/lehrrettungswache/internships', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
  return (await res.json()) as InternshipListItem;
}

export async function updateInternship(
  internshipId: string,
  payload: {
    name: string;
    description?: string | null;
    trackStandbyHours?: boolean;
    trackIncidents?: boolean;
    standbyHours?: number | null;
    standbyHoursExtension?: number | null;
    incidents?: number | null;
    incidentsExtension?: number | null;
  }
): Promise<InternshipListItem> {
  const res = await adminFetch(`/lehrrettungswache/internships/${internshipId}`, {
    method: 'PATCH',
    body: JSON.stringify(payload),
  });
  return (await res.json()) as InternshipListItem;
}

export async function deleteInternship(internshipId: string): Promise<void> {
  await adminFetch(`/lehrrettungswache/internships/${internshipId}`, { method: 'DELETE' });
}

export async function fetchMemberInternships(
  status: 'active' | 'completed' | 'cancelled' | 'all' = 'active'
): Promise<MemberInternshipListItem[]> {
  const query = new URLSearchParams();
  if (status !== 'all') {
    query.set('status', status);
  }
  const qs = query.toString();
  const res = await adminFetch(`/lehrrettungswache/member-internships${qs ? `?${qs}` : ''}`);
  return (await res.json()) as MemberInternshipListItem[];
}

export async function createMemberInternship(payload: {
  userId: string;
  internshipId: string;
  mainPreceptorUserId: string;
  startedAt: string;
  completedAt?: string | null;
  status: 'active' | 'completed' | 'cancelled';
  sendEmail?: boolean;
}): Promise<MemberInternshipDetailItem> {
  const res = await adminFetch('/lehrrettungswache/member-internships', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
  return (await res.json()) as MemberInternshipDetailItem;
}

export async function fetchMemberInternship(memberInternshipId: string): Promise<MemberInternshipDetailItem> {
  const res = await adminFetch(`/lehrrettungswache/member-internships/${memberInternshipId}`);
  return (await res.json()) as MemberInternshipDetailItem;
}

export async function fetchAdminMemberInternshipEvaluationStats(
  memberInternshipId: string
): Promise<MemberInternshipEvaluationStats> {
  const res = await adminFetch(
    `/lehrrettungswache/member-internships/${memberInternshipId}/evaluation-stats`
  );
  if (!res.ok) {
    throw new Error('Failed to load evaluation stats');
  }
  return (await res.json()) as MemberInternshipEvaluationStats;
}

export async function fetchAdminMemberInternshipEvaluationFeedbacks(
  memberInternshipId: string,
  evaluationPointId: string
): Promise<MemberInternshipEvaluationFeedbackItem[]> {
  const res = await adminFetch(
    `/lehrrettungswache/member-internships/${memberInternshipId}/evaluation-points/${evaluationPointId}/feedbacks`
  );
  if (!res.ok) {
    throw new Error('Failed to load evaluation feedbacks');
  }
  return (await res.json()) as MemberInternshipEvaluationFeedbackItem[];
}

export async function updateMemberInternship(
  memberInternshipId: string,
  payload: {
    mainPreceptorUserId: string;
    startedAt: string;
    completedAt?: string | null;
    status: 'active' | 'completed' | 'cancelled';
  }
): Promise<MemberInternshipDetailItem> {
  const res = await adminFetch(`/lehrrettungswache/member-internships/${memberInternshipId}`, {
    method: 'PATCH',
    body: JSON.stringify(payload),
  });
  return (await res.json()) as MemberInternshipDetailItem;
}

export async function addMemberInternshipProlongation(
  memberInternshipId: string,
  payload: { standbyHours: number; incidents?: number }
): Promise<MemberInternshipDetailItem> {
  const res = await adminFetch(
    `/lehrrettungswache/member-internships/${memberInternshipId}/prolongations`,
    {
      method: 'POST',
      body: JSON.stringify(payload),
    }
  );
  return (await res.json()) as MemberInternshipDetailItem;
}

export async function removeMemberInternshipProlongation(
  memberInternshipId: string,
  prolongationId: string
): Promise<MemberInternshipDetailItem> {
  const res = await adminFetch(
    `/lehrrettungswache/member-internships/${memberInternshipId}/prolongations/${prolongationId}`,
    { method: 'DELETE' }
  );
  return (await res.json()) as MemberInternshipDetailItem;
}

export async function fetchEvaluationPointCategories(): Promise<EvaluationPointCategoryListItem[]> {
  const res = await adminFetch('/lehrrettungswache/evaluation-point-categories');
  return (await res.json()) as EvaluationPointCategoryListItem[];
}

export async function createEvaluationPointCategory(
  payload: { name: string }
): Promise<EvaluationPointCategoryListItem> {
  const res = await adminFetch('/lehrrettungswache/evaluation-point-categories', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
  return (await res.json()) as EvaluationPointCategoryListItem;
}

export async function updateEvaluationPointCategory(
  categoryId: string,
  payload: { name: string }
): Promise<EvaluationPointCategoryListItem> {
  const res = await adminFetch(`/lehrrettungswache/evaluation-point-categories/${categoryId}`, {
    method: 'PATCH',
    body: JSON.stringify(payload),
  });
  return (await res.json()) as EvaluationPointCategoryListItem;
}

export async function deleteEvaluationPointCategory(categoryId: string): Promise<void> {
  await adminFetch(`/lehrrettungswache/evaluation-point-categories/${categoryId}`, {
    method: 'DELETE',
  });
}

export async function fetchEvaluationPoints(): Promise<EvaluationPointListItem[]> {
  const res = await adminFetch('/lehrrettungswache/evaluation-points');
  return (await res.json()) as EvaluationPointListItem[];
}

export async function createEvaluationPoint(payload: {
  categoryId: string;
  name: string;
  description?: string | null;
}): Promise<EvaluationPointListItem> {
  const res = await adminFetch('/lehrrettungswache/evaluation-points', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
  return (await res.json()) as EvaluationPointListItem;
}

export async function updateEvaluationPoint(
  pointId: string,
  payload: { categoryId: string; name: string; description?: string | null }
): Promise<EvaluationPointListItem> {
  const res = await adminFetch(`/lehrrettungswache/evaluation-points/${pointId}`, {
    method: 'PATCH',
    body: JSON.stringify(payload),
  });
  return (await res.json()) as EvaluationPointListItem;
}

export async function deleteEvaluationPoint(pointId: string): Promise<void> {
  await adminFetch(`/lehrrettungswache/evaluation-points/${pointId}`, { method: 'DELETE' });
}

export async function fetchInternshipEvaluationPoints(
  internshipId: string
): Promise<InternshipEvaluationPointItem[]> {
  const res = await adminFetch(
    `/lehrrettungswache/internships/${internshipId}/evaluation-points`
  );
  return (await res.json()) as InternshipEvaluationPointItem[];
}

export async function assignInternshipEvaluationPoint(
  internshipId: string,
  payload: {
    evaluationPointId: string;
    isRequired: boolean;
    requiredEvaluationCount?: number | null;
  }
): Promise<void> {
  await adminFetch(`/lehrrettungswache/internships/${internshipId}/evaluation-points`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function updateInternshipEvaluationPoint(
  internshipId: string,
  pointId: string,
  payload: { isRequired: boolean; requiredEvaluationCount?: number | null }
): Promise<void> {
  await adminFetch(
    `/lehrrettungswache/internships/${internshipId}/evaluation-points/${pointId}`,
    {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }
  );
}

export async function removeInternshipEvaluationPoint(
  internshipId: string,
  pointId: string
): Promise<void> {
  await adminFetch(
    `/lehrrettungswache/internships/${internshipId}/evaluation-points/${pointId}`,
    { method: 'DELETE' }
  );
}

// ---- Lehrrettungswache catalog import/export ----

export interface CatalogExportCategory {
  name: string;
}

export interface CatalogExportEvaluationPoint {
  categoryName: string;
  name: string;
  description: string | null;
}

export interface CatalogExportInternshipPoint {
  categoryName: string;
  pointName: string;
  isRequired: boolean;
  requiredEvaluationCount: number | null;
}

export interface CatalogExportInternship {
  name: string;
  description: string | null;
  standbyHours: number | null;
  standbyHoursExtension: number | null;
  evaluationPoints: CatalogExportInternshipPoint[];
}

export interface CatalogExport {
  version: number;
  exportedAt?: string;
  categories: CatalogExportCategory[];
  evaluationPoints: CatalogExportEvaluationPoint[];
  internships: CatalogExportInternship[];
}

export interface CatalogImportResult {
  categoriesCreated: number;
  categoriesSkipped: number;
  evaluationPointsCreated: number;
  evaluationPointsSkipped: number;
  internshipsCreated: number;
  internshipsUpdated: number;
  assignmentsUpserted: number;
}

export async function exportLehrrettungswacheCatalog(): Promise<CatalogExport> {
  const res = await adminFetch('/lehrrettungswache/export');
  return (await res.json()) as CatalogExport;
}

export async function importLehrrettungswacheCatalog(
  data: CatalogExport
): Promise<CatalogImportResult> {
  const res = await adminFetch('/lehrrettungswache/import', {
    method: 'POST',
    body: JSON.stringify(data),
  });
  return (await res.json()) as CatalogImportResult;
}

// ---- Kiosk displays ----

export interface KioskUnitLayoutDto {
  unitId: string;
  sortOrder: number;
  colSpan: number;
  shiftsBeforeCurrent: number | null;
  shiftsAfterCurrent: number | null;
}

export type KioskThemeDto = 'light' | 'dark' | 'system';

export type KioskCalendarWindowModeDto = 'days' | 'events';

export interface KioskDisplayIcalFeedDto {
  feedId: string;
  name: string;
  color: string;
  icon: string;
  refreshIntervalSeconds: number;
  sortOrder: number;
  fetchedAt: string | null;
  lastError: string | null;
}

export interface KioskDisplayIcalFeedInputDto {
  feedId: string;
  refreshIntervalSeconds: number;
  sortOrder: number;
}

export interface KioskDisplaySettingsDto {
  shiftsBeforeCurrent: number;
  shiftsAfterCurrent: number;
  showPositionNames: boolean;
  showClock: boolean;
  showAlarms: boolean;
  alarmVisibleMinutes: number;
  showResponses: boolean;
  title: string | null;
  refreshIntervalSeconds: number;
  theme: KioskThemeDto;
  unitLayouts: KioskUnitLayoutDto[];
  calendarColumnWidthPercent: number;
  calendarWindowMode: KioskCalendarWindowModeDto;
  calendarWindowDays: number;
  calendarWindowEvents: number;
}

export interface KioskDisplayListItemDto {
  id: string;
  name: string;
  unitIds: string[];
  settings: KioskDisplaySettingsDto;
  createdAt: string;
  updatedAt: string;
  /** Set by the list endpoint; the token stops working at `tokenExpiresAt` (null = never). */
  lastUsedAt?: string | null;
  tokenExpiresAt?: string | null;
}

export interface KioskDisplayDetailDto extends KioskDisplayListItemDto {
  icalFeeds: KioskDisplayIcalFeedDto[];
}

export interface KioskDisplayCreateResultDto extends KioskDisplayListItemDto {
  plaintextToken: string;
}

export interface RotateKioskTokenResultDto {
  plaintextToken: string;
}

export async function listKioskDisplays(): Promise<KioskDisplayListItemDto[]> {
  const res = await adminFetch('/kiosk-displays');
  return (await res.json()) as KioskDisplayListItemDto[];
}

export async function getKioskDisplay(id: string): Promise<KioskDisplayDetailDto> {
  const res = await adminFetch(`/kiosk-displays/${id}`);
  return (await res.json()) as KioskDisplayDetailDto;
}

export async function createKioskDisplay(payload: {
  name: string;
  unitIds: string[];
  settings?: Partial<KioskDisplaySettingsDto>;
}): Promise<KioskDisplayCreateResultDto> {
  const res = await adminFetch('/kiosk-displays', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
  return (await res.json()) as KioskDisplayCreateResultDto;
}

export async function updateKioskDisplay(
  id: string,
  payload: {
    name?: string;
    unitIds?: string[];
    settings?: Partial<KioskDisplaySettingsDto>;
    icalFeeds?: KioskDisplayIcalFeedInputDto[];
  }
): Promise<KioskDisplayDetailDto> {
  const res = await adminFetch(`/kiosk-displays/${id}`, {
    method: 'PATCH',
    body: JSON.stringify(payload),
  });
  return (await res.json()) as KioskDisplayDetailDto;
}

export async function rotateKioskDisplayToken(id: string): Promise<RotateKioskTokenResultDto> {
  const res = await adminFetch(`/kiosk-displays/${id}/rotate-token`, { method: 'POST' });
  return (await res.json()) as RotateKioskTokenResultDto;
}

export async function deleteKioskDisplay(id: string): Promise<void> {
  await adminFetch(`/kiosk-displays/${id}`, { method: 'DELETE' });
}

// ---- Kiosk iCal calendars ----
// External calendars selectable on a kiosk display (`kind = 'ical'` rows of /admin/calendars).
// Create/update/delete live in `calendars-api.ts`.

export interface KioskIcalFeedListItemDto {
  id: string;
  name: string;
  url: string;
  kind: string;
  color: string;
  icon: string;
  createdAt: string;
  updatedAt: string;
  fetchedAt: string | null;
  lastError: string | null;
}

export async function listKioskCalendars(): Promise<KioskIcalFeedListItemDto[]> {
  const res = await adminFetch('/kiosk-calendars');
  return (await res.json()) as KioskIcalFeedListItemDto[];
}
