import type { CSSProperties } from 'react';
import {
  Briefcase,
  Calendar,
  CalendarDays,
  Car,
  Clock,
  Flame,
  GraduationCap,
  Heart,
  Home,
  MapPin,
  PartyPopper,
  Plane,
  Star,
  Stethoscope,
  Trophy,
  Users,
  Wrench,
  type LucideIcon,
} from 'lucide-react';
import {
  DEFAULT_KIOSK_CALENDAR_ICON,
  type KioskCalendarIconId,
  isKioskCalendarIconId,
} from '@/lib/kiosk-calendar-appearance';

const ICON_MAP: Record<KioskCalendarIconId, LucideIcon> = {
  calendar: Calendar,
  'calendar-days': CalendarDays,
  briefcase: Briefcase,
  users: Users,
  home: Home,
  car: Car,
  plane: Plane,
  heart: Heart,
  stethoscope: Stethoscope,
  'graduation-cap': GraduationCap,
  wrench: Wrench,
  flame: Flame,
  star: Star,
  trophy: Trophy,
  'party-popper': PartyPopper,
  'map-pin': MapPin,
  clock: Clock,
};

export function normalizeKioskCalendarIcon(value: string | null | undefined): KioskCalendarIconId {
  const id = (value ?? '').trim().toLowerCase();
  return isKioskCalendarIconId(id) ? id : DEFAULT_KIOSK_CALENDAR_ICON;
}

export function KioskCalendarIcon({
  icon,
  className,
  style,
}: {
  icon: string;
  className?: string;
  style?: CSSProperties;
}) {
  const Icon = ICON_MAP[normalizeKioskCalendarIcon(icon)];
  return <Icon className={className} style={style} aria-hidden />;
}
