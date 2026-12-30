import { useMemo, type CSSProperties } from 'react';
import type { KioskIcalEvent } from '@/lib/api';
import { KioskCalendarIcon } from '@/components/KioskCalendarIcon';
import { normalizeKioskCalendarColor } from '@/lib/kiosk-calendar-appearance';
import { cn } from '@/lib/utils';

export interface CalendarFeedView {
  name: string;
  color: string;
  icon: string;
  events: KioskIcalEvent[];
}

function formatEventTime(ev: KioskIcalEvent): string {
  if (ev.allDay) return 'Ganztägig';
  const s = new Date(ev.startAt).toLocaleTimeString('fr-LU', { hour: '2-digit', minute: '2-digit' });
  const e = new Date(ev.endAt).toLocaleTimeString('fr-LU', { hour: '2-digit', minute: '2-digit' });
  return `${s} – ${e}`;
}

function formatDayLabel(date: Date): string {
  const today = new Date();
  const sameDay =
    date.getFullYear() === today.getFullYear() &&
    date.getMonth() === today.getMonth() &&
    date.getDate() === today.getDate();
  if (sameDay) return 'Heute';
  return date.toLocaleDateString('de-LU', { weekday: 'long', day: '2-digit', month: '2-digit' });
}

function dayKey(iso: string): string {
  const d = new Date(iso);
  return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
}

export function CalendarEventsColumn({
  calendars,
  title = 'Kalender',
  className,
  style,
  variant = 'panel',
}: {
  calendars: CalendarFeedView[];
  title?: string;
  className?: string;
  style?: CSSProperties;
  /** `panel` = kiosk sidebar; `embedded` = inside overview Card */
  variant?: 'panel' | 'embedded';
}) {
  const calendarCount = calendars.length;
  const embedded = variant === 'embedded';

  const grouped = useMemo(() => {
    const all: Array<
      KioskIcalEvent & { feedName: string; feedColor: string; feedIcon: string }
    > = [];
    for (const cal of calendars) {
      for (const ev of cal.events) {
        all.push({
          ...ev,
          feedName: cal.name,
          feedColor: cal.color,
          feedIcon: cal.icon,
        });
      }
    }
    all.sort((a, b) => new Date(a.startAt).getTime() - new Date(b.startAt).getTime());

    const byDay = new Map<
      string,
      Array<KioskIcalEvent & { feedName: string; feedColor: string; feedIcon: string }>
    >();
    for (const ev of all) {
      const key = dayKey(ev.startAt);
      const list = byDay.get(key) ?? [];
      list.push(ev);
      byDay.set(key, list);
    }
    return [...byDay.entries()].sort(([a], [b]) => a.localeCompare(b));
  }, [calendars]);

  return (
    <div
      className={cn(
        'flex min-h-0 flex-col',
        !embedded &&
          'shrink-0 overflow-hidden rounded-xl border border-border bg-card shadow-sm',
        className
      )}
      style={style}
    >
      {title ? (
        <ColumnHeader embedded={embedded}>{title}</ColumnHeader>
      ) : null}
      {grouped.length === 0 ? (
        <CalendarEmpty embedded={embedded} />
      ) : (
        <div
          className={cn(
            embedded ? 'px-1' : 'min-h-0 flex-1 overflow-y-auto px-3 py-2 sm:px-4'
          )}
        >
          <div className={cn('space-y-4', embedded && 'space-y-3')}>
            {grouped.map(([key, events]) => {
              const labelDate = new Date(events[0]!.startAt);
              return (
                <section key={key}>
                  <h3
                    className={cn(
                      'mb-2 font-medium capitalize text-muted-foreground',
                      embedded && 'text-xs'
                    )}
                    style={
                      embedded ? undefined : { fontSize: 'clamp(0.75rem, 1.2vw, 0.9rem)' }
                    }
                  >
                    {formatDayLabel(labelDate)}
                  </h3>
                  <ul className={cn('space-y-2', embedded && 'space-y-1.5')}>
                    {events.map((ev) => {
                      const accent = normalizeKioskCalendarColor(ev.feedColor);
                      return (
                        <li
                          key={ev.id}
                          className={cn(
                            'flex gap-2 rounded-lg border border-border/80 bg-muted/30 py-2 pl-2 pr-3',
                            embedded && 'py-1.5 pl-1.5 pr-2'
                          )}
                          style={{ borderLeftWidth: 4, borderLeftColor: accent }}
                        >
                          <span
                            className={cn(
                              'mt-0.5 flex shrink-0 items-center justify-center rounded-md',
                              embedded ? 'h-6 w-6' : 'h-7 w-7'
                            )}
                            style={{ backgroundColor: `${accent}22`, color: accent }}
                          >
                            <KioskCalendarIcon
                              icon={ev.feedIcon}
                              className={embedded ? 'h-3 w-3' : 'h-3.5 w-3.5'}
                            />
                          </span>
                          <div className="min-w-0 flex-1">
                            <p
                              className="font-medium text-foreground"
                              style={
                                embedded
                                  ? { fontSize: '0.9rem' }
                                  : { fontSize: 'clamp(0.85rem, 1.5vw, 1rem)' }
                              }
                            >
                              {ev.summary}
                            </p>
                            <p
                              className="tabular-nums text-muted-foreground"
                              style={
                                embedded
                                  ? { fontSize: '0.75rem' }
                                  : { fontSize: 'clamp(0.7rem, 1.1vw, 0.85rem)' }
                              }
                            >
                              {formatEventTime(ev)}
                            </p>
                            {ev.location ? (
                              <p
                                className="text-muted-foreground"
                                style={
                                  embedded
                                    ? { fontSize: '0.7rem' }
                                    : { fontSize: 'clamp(0.65rem, 1vw, 0.8rem)' }
                                }
                              >
                                {ev.location}
                              </p>
                            ) : null}
                            {calendarCount > 1 ? (
                              <p className="mt-0.5 text-xs text-muted-foreground/80">
                                {ev.feedName}
                              </p>
                            ) : null}
                          </div>
                        </li>
                      );
                    })}
                  </ul>
                </section>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}

function ColumnHeader({
  children,
  embedded,
}: {
  children: string;
  embedded: boolean;
}) {
  if (embedded) {
    return null;
  }
  return (
    <ColumnHeaderPanel>
      <h2
        className="font-semibold text-foreground"
        style={{ fontSize: 'clamp(0.95rem, 1.8vw, 1.15rem)' }}
      >
        {children}
      </h2>
    </ColumnHeaderPanel>
  );
}

function ColumnHeaderPanel({ children }: { children: React.ReactNode }) {
  return (
    <div className="shrink-0 border-b border-border px-4 py-3">{children}</div>
  );
}

function CalendarEmpty({ embedded }: { embedded: boolean }) {
  return (
    <div
      className={cn(
        'flex items-center justify-center text-center text-muted-foreground',
        embedded ? 'py-8' : 'flex-1 p-6'
      )}
    >
      <p style={embedded ? { fontSize: '0.9rem' } : { fontSize: 'clamp(0.85rem, 1.4vw, 1rem)' }}>
        Keine Termine
      </p>
    </div>
  );
}
