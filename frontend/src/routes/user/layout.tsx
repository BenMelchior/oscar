import { Link, Outlet, useLocation } from '@tanstack/react-router';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { Calendar, CalendarSync, LayoutDashboard, Bell, User } from 'lucide-react';
import { useQuery } from '@tanstack/react-query';
import { fetchMe } from '@/lib/auth';
import { CALDAV_PERMISSION } from '@/lib/route-guards';
import { cn } from '@/lib/utils';

const userNavItems = [
  {
    to: '/user/settings' as const,
    label: 'Profil',
    icon: User,
    exact: true,
  },
  {
    to: '/user/settings/overview' as const,
    label: 'Übersicht',
    icon: LayoutDashboard,
  },
  {
    to: '/user/settings/notifications' as const,
    label: 'Benachrichtigungen',
    icon: Bell,
    requiresPermission: 'alarms:subscribe_interventions' as const,
  },
  {
    to: '/user/calendar' as const,
    label: 'Kalender',
    icon: Calendar,
  },
  {
    to: '/user/caldav' as const,
    label: 'Kalender-Apps',
    icon: CalendarSync,
    requiresPermission: CALDAV_PERMISSION,
  },
];

export function UserLayout() {
  const location = useLocation();
  const { data: user } = useQuery({ queryKey: ['me'], queryFn: fetchMe });

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader title="Mein Bereich" />

        <div className="flex flex-col gap-8 lg:flex-row lg:items-start">
          <aside className="shrink-0 lg:w-60">
            <nav
              className="rounded-2xl border border-border/70 bg-card/60 p-2 backdrop-blur-sm"
              aria-label="Bereichsnavigation"
            >
              <p className="px-3 pb-2 pt-1 text-xs font-medium uppercase tracking-wide text-muted-foreground">
                Einstellungen
              </p>
              <ul className="space-y-0.5">
                {userNavItems
                  .filter((item) => {
                    if (!('requiresPermission' in item) || !item.requiresPermission) {
                      return true;
                    }
                    return user?.permissions?.includes(item.requiresPermission) ?? false;
                  })
                  .map((item) => {
                  const active = item.exact
                    ? location.pathname === item.to
                    : location.pathname === item.to ||
                      location.pathname.startsWith(`${item.to}/`);
                  const Icon = item.icon;
                  return (
                    <li key={item.to}>
                      <Link
                        to={item.to}
                        className={cn(
                          'flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition-all duration-200',
                          active
                            ? 'bg-primary text-primary-foreground shadow-sm'
                            : 'text-muted-foreground hover:bg-accent/70 hover:text-foreground'
                        )}
                      >
                        <Icon className="h-[1.125rem] w-[1.125rem] shrink-0 opacity-90" />
                        <span className="min-w-0 flex-1">{item.label}</span>
                      </Link>
                    </li>
                  );
                })}
              </ul>
            </nav>
          </aside>

          <div className="min-w-0 flex-1">
            <Outlet />
          </div>
        </div>
      </div>
    </AppLayout>
  );
}
