import type { ActivityStatusFilter } from '@/lib/activities-api';

export interface ActivitiesSearch {
  /** `YYYY-MM`; empty = current month. */
  month: string;
  groupId: string;
  categoryId: string;
  status: ActivityStatusFilter;
}

export const ACTIVITIES_LIST_SEARCH: ActivitiesSearch = {
  month: '',
  groupId: '',
  categoryId: '',
  status: 'all',
};

export function validateActivitiesSearch(search: Record<string, unknown>): ActivitiesSearch {
  const status = search.status;
  return {
    month:
      typeof search.month === 'string' && /^\d{4}-\d{2}$/.test(search.month) ? search.month : '',
    groupId: typeof search.groupId === 'string' ? search.groupId : '',
    categoryId: typeof search.categoryId === 'string' ? search.categoryId : '',
    status: status === 'open' || status === 'closed' ? status : 'all',
  };
}

export interface NewActivitySearch {
  calendarId: string;
  eventUid: string;
  occurrenceStart: string;
}

export function validateNewActivitySearch(search: Record<string, unknown>): NewActivitySearch {
  return {
    calendarId: typeof search.calendarId === 'string' ? search.calendarId : '',
    eventUid: typeof search.eventUid === 'string' ? search.eventUid : '',
    occurrenceStart: typeof search.occurrenceStart === 'string' ? search.occurrenceStart : '',
  };
}

export interface RespondSearch {
  token: string;
}

export function validateRespondSearch(search: Record<string, unknown>): RespondSearch {
  return { token: typeof search.token === 'string' ? search.token : '' };
}
