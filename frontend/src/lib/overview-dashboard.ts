export type OverviewDashboardWidgetId =
  | 'current_shift'
  | 'calendar'
  | 'intervention_stats'
  | 'recent_interventions'
  | 'rosters'
  | 'activity_surveys';

export interface OverviewDashboardWidget {
  id: OverviewDashboardWidgetId;
  visible: boolean;
}

export const OVERVIEW_DASHBOARD_WIDGET_IDS: OverviewDashboardWidgetId[] = [
  'current_shift',
  'calendar',
  'intervention_stats',
  'recent_interventions',
  'rosters',
  'activity_surveys',
];

export const OVERVIEW_DASHBOARD_WIDGET_LABELS: Record<OverviewDashboardWidgetId, string> = {
  current_shift: 'Aktuelle Schicht',
  calendar: 'Kalender',
  intervention_stats: 'Einsatzstatistik',
  recent_interventions: 'Letzte Einsätze',
  rosters: 'Dienstpläne',
  activity_surveys: 'Offene Umfragen',
};

export const DEFAULT_RECENT_INTERVENTIONS_HOURS = 2;
export const RECENT_INTERVENTIONS_HOURS_MIN = 1;
export const RECENT_INTERVENTIONS_HOURS_MAX = 48;

export function recentInterventionsTitle(hours: number): string {
  const clamped = Math.min(
    RECENT_INTERVENTIONS_HOURS_MAX,
    Math.max(RECENT_INTERVENTIONS_HOURS_MIN, hours)
  );
  return `Letzte Einsätze (${clamped} Std.)`;
}

export function defaultOverviewDashboardWidgets(): OverviewDashboardWidget[] {
  return OVERVIEW_DASHBOARD_WIDGET_IDS.map((id) => ({ id, visible: true }));
}

export function parseOverviewDashboardWidgets(raw: unknown): OverviewDashboardWidget[] {
  if (!Array.isArray(raw)) return defaultOverviewDashboardWidgets();

  const parsed: OverviewDashboardWidget[] = [];
  const seen = new Set<OverviewDashboardWidgetId>();

  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const row = item as Record<string, unknown>;
    const id = String(row.id ?? '');
    if (!OVERVIEW_DASHBOARD_WIDGET_IDS.includes(id as OverviewDashboardWidgetId)) continue;
    const widgetId = id as OverviewDashboardWidgetId;
    if (seen.has(widgetId)) continue;
    seen.add(widgetId);
    parsed.push({
      id: widgetId,
      visible: Boolean(row.visible ?? true),
    });
  }

  for (const id of OVERVIEW_DASHBOARD_WIDGET_IDS) {
    if (!seen.has(id)) {
      parsed.push({ id, visible: true });
    }
  }

  return parsed;
}

export function moveWidget(
  widgets: OverviewDashboardWidget[],
  fromIndex: number,
  toIndex: number
): OverviewDashboardWidget[] {
  if (fromIndex === toIndex || fromIndex < 0 || toIndex < 0) return widgets;
  if (fromIndex >= widgets.length || toIndex >= widgets.length) return widgets;
  const next = [...widgets];
  const [item] = next.splice(fromIndex, 1);
  next.splice(toIndex, 0, item);
  return next;
}

export function setWidgetVisible(
  widgets: OverviewDashboardWidget[],
  id: OverviewDashboardWidgetId,
  visible: boolean
): OverviewDashboardWidget[] {
  return widgets.map((w) => (w.id === id ? { ...w, visible } : w));
}

export function visibleDashboardWidgets(
  widgets: OverviewDashboardWidget[],
  options: { canReadCalendars: boolean; canReadAlarms: boolean }
): OverviewDashboardWidget[] {
  return widgets.filter((w) => {
    if (!w.visible) return false;
    if (w.id === 'calendar' && !options.canReadCalendars) return false;
    if (w.id === 'intervention_stats' && !options.canReadAlarms) return false;
    if (w.id === 'recent_interventions' && !options.canReadAlarms) return false;
    return true;
  });
}
