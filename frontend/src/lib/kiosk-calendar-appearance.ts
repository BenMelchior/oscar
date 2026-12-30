/** Kebab-case ids stored in the database; must match backend allowlist. */
export const KIOSK_CALENDAR_ICON_IDS = [
  'calendar',
  'calendar-days',
  'briefcase',
  'users',
  'home',
  'car',
  'plane',
  'heart',
  'stethoscope',
  'graduation-cap',
  'wrench',
  'flame',
  'star',
  'trophy',
  'party-popper',
  'map-pin',
  'clock',
] as const;

export type KioskCalendarIconId = (typeof KIOSK_CALENDAR_ICON_IDS)[number];

export const KIOSK_CALENDAR_ICON_LABELS: Record<KioskCalendarIconId, string> = {
  calendar: 'Kalender',
  'calendar-days': 'Kalender (Tage)',
  briefcase: 'Arbeit',
  users: 'Team',
  home: 'Zuhause',
  car: 'Fahrzeug',
  plane: 'Reise',
  heart: 'Privat',
  stethoscope: 'Medizin',
  'graduation-cap': 'Ausbildung',
  wrench: 'Technik',
  flame: 'Einsatz',
  star: 'Wichtig',
  trophy: 'Sport',
  'party-popper': 'Feier',
  'map-pin': 'Ort',
  clock: 'Zeit',
};

export const DEFAULT_KIOSK_CALENDAR_COLOR = '#3b82f6';
export const DEFAULT_KIOSK_CALENDAR_ICON: KioskCalendarIconId = 'calendar';

export const KIOSK_CALENDAR_COLOR_PRESETS = [
  '#3b82f6',
  '#2563eb',
  '#0ea5e9',
  '#06b6d4',
  '#14b8a6',
  '#22c55e',
  '#84cc16',
  '#eab308',
  '#f97316',
  '#ef4444',
  '#ec4899',
  '#a855f7',
  '#6366f1',
  '#64748b',
] as const;

export function isKioskCalendarIconId(value: string): value is KioskCalendarIconId {
  return (KIOSK_CALENDAR_ICON_IDS as readonly string[]).includes(value);
}

export function normalizeKioskCalendarColor(value: string | null | undefined): string {
  const v = (value ?? '').trim();
  return /^#[0-9A-Fa-f]{6}$/.test(v) ? v : DEFAULT_KIOSK_CALENDAR_COLOR;
}
