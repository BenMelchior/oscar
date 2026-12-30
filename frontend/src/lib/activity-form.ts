import type {
  ActivityDetail,
  ActivityGroupOption,
  CreateActivityRequest,
} from '@/lib/activities-api';
import { dateTimeInputToIso, toDateTimeInput } from '@/lib/calendar-dates';

export const SELECT_CLASS =
  'flex h-10 w-full rounded-md border border-input bg-background px-3 py-2 text-sm disabled:opacity-60';

export interface GroupSelectOption {
  id: string;
  label: string;
}

/**
 * Orders groups depth-first with indented labels so a native `<select>` shows the hierarchy.
 * A group whose parent the viewer can't see is shown at the top level.
 */
export function groupSelectOptions(groups: ActivityGroupOption[]): GroupSelectOption[] {
  const visible = new Set(groups.map((g) => g.id));
  const byParent = new Map<string | null, ActivityGroupOption[]>();
  for (const g of groups) {
    const key = g.parentId && visible.has(g.parentId) ? g.parentId : null;
    const siblings = byParent.get(key) ?? [];
    siblings.push(g);
    byParent.set(key, siblings);
  }
  for (const siblings of byParent.values()) {
    siblings.sort((a, b) => a.name.localeCompare(b.name, 'de'));
  }
  const out: GroupSelectOption[] = [];
  const walk = (parentId: string | null, depth: number) => {
    for (const g of byParent.get(parentId) ?? []) {
      // Leading normal spaces are collapsed inside <option>; non-breaking ones survive.
      const indent = depth > 0 ? '\u00a0\u00a0\u00a0\u00a0'.repeat(depth - 1) + '\u00a0\u00a0└\u00a0' : '';
      out.push({ id: g.id, label: `${indent}${g.name}` });
      walk(g.id, depth + 1);
    }
  };
  walk(null, 0);
  return out;
}

export interface ActivityFormValues {
  categoryId: string;
  groupId: string;
  description: string;
  /** `datetime-local` values. */
  start: string;
  end: string;
  surveyOpensAt: string;
}

export interface ActivityFormPrefill {
  start?: Date;
  end?: Date;
  description?: string;
}

function defaultStart(): Date {
  const d = new Date();
  d.setDate(d.getDate() + 1);
  d.setHours(19, 0, 0, 0);
  return d;
}

export function initialFormValues(
  activity: ActivityDetail | null,
  prefill?: ActivityFormPrefill
): ActivityFormValues {
  if (activity) {
    return {
      categoryId: activity.categoryId,
      groupId: activity.groupId,
      description: activity.description ?? '',
      start: toDateTimeInput(new Date(activity.startAt)),
      end: toDateTimeInput(new Date(activity.endAt)),
      surveyOpensAt: activity.surveyOpensAt
        ? toDateTimeInput(new Date(activity.surveyOpensAt))
        : '',
    };
  }
  const start = prefill?.start ?? defaultStart();
  const end = prefill?.end ?? new Date(start.getTime() + 2 * 60 * 60 * 1000);
  return {
    categoryId: '',
    groupId: '',
    description: prefill?.description ?? '',
    start: toDateTimeInput(start),
    end: toDateTimeInput(end),
    surveyOpensAt: '',
  };
}

/** Throws a German message on invalid input. */
export function buildActivityPayload(values: ActivityFormValues): CreateActivityRequest {
  if (!values.categoryId) throw new Error('Bitte eine Kategorie wählen');
  if (!values.groupId) throw new Error('Bitte eine Gruppe wählen');
  const startAt = dateTimeInputToIso(values.start);
  const endAt = dateTimeInputToIso(values.end);
  if (!startAt) throw new Error('Bitte einen Beginn angeben');
  if (!endAt) throw new Error('Bitte ein Ende angeben');
  if (new Date(endAt).getTime() <= new Date(startAt).getTime()) {
    throw new Error('Ende muss nach dem Beginn liegen');
  }
  let surveyOpensAt: string | null = null;
  if (values.surveyOpensAt.trim()) {
    surveyOpensAt = dateTimeInputToIso(values.surveyOpensAt);
    if (!surveyOpensAt) throw new Error('Ungültiger Umfragestart');
    if (new Date(surveyOpensAt).getTime() >= new Date(startAt).getTime()) {
      throw new Error('Umfragestart muss vor dem Beginn liegen');
    }
  }
  const description = values.description.trim();
  return {
    categoryId: values.categoryId,
    groupId: values.groupId,
    description: description ? description : null,
    startAt,
    endAt,
    surveyOpensAt,
  };
}
