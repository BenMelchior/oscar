import type { CSSProperties } from 'react';
import type { KioskCalendarsPayload } from '@/lib/api';
import { CalendarEventsColumn } from '@/components/CalendarEventsColumn';
import { cn } from '@/lib/utils';

export function KioskCalendarColumn({
  data,
  className,
  style,
}: {
  data: KioskCalendarsPayload;
  className?: string;
  style?: CSSProperties;
}) {
  return (
    <CalendarEventsColumn
      calendars={data.calendars.map((cal) => ({
        name: cal.name,
        color: cal.color,
        icon: cal.icon,
        events: cal.events,
      }))}
      className={cn(className)}
      style={style}
      variant="panel"
    />
  );
}
