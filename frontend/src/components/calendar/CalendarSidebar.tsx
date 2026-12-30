import { Link } from "@tanstack/react-router";
import { KioskCalendarIcon } from "@/components/KioskCalendarIcon";
import { Card, CardContent } from "@/components/ui/card";
import type { CalendarListItem } from "@/lib/calendars-api";
import { normalizeKioskCalendarColor } from "@/lib/kiosk-calendar-appearance";
import { cn } from "@/lib/utils";
import { Loader2 } from "lucide-react";

export function CalendarSidebar({
  calendars,
  hidden,
  onToggle,
  loading,
  canManage,
}: {
  calendars: CalendarListItem[];
  hidden: Set<string>;
  onToggle: (id: string) => void;
  loading: boolean;
  canManage: boolean;
}) {
  return (
    <Card className="h-fit">
      <CardContent className="space-y-2 p-4">
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-semibold">Kalender</h2>
          {canManage ? (
            <Link
              to="/admin/calendars"
              className="text-xs text-muted-foreground underline underline-offset-2"
            >
              Verwalten
            </Link>
          ) : null}
        </div>
        {loading ? (
          <div className="flex items-center gap-2 py-2 text-sm text-muted-foreground">
            <Loader2 className="h-4 w-4 animate-spin" /> Laden …
          </div>
        ) : calendars.length === 0 ? (
          <p className="text-sm text-muted-foreground">
            Dir sind noch keine Kalender freigegeben.
          </p>
        ) : (
          <ul className="space-y-1">
            {calendars.map((c) => {
              const color = normalizeKioskCalendarColor(c.color);
              const visible = !hidden.has(c.id);
              return (
                <li key={c.id}>
                  <button
                    type="button"
                    onClick={() => onToggle(c.id)}
                    aria-pressed={visible}
                    className={cn(
                      "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-muted/60",
                      !visible && "text-muted-foreground",
                    )}
                  >
                    <span
                      className="flex h-5 w-5 shrink-0 items-center justify-center rounded border"
                      style={{
                        backgroundColor: visible ? `${color}26` : "transparent",
                        borderColor: color,
                        color,
                      }}
                    >
                      <KioskCalendarIcon icon={c.icon} className="h-3 w-3" />
                    </span>
                    <span className="min-w-0 flex-1 truncate">{c.name}</span>
                    {c.kind === "ical" ? (
                      <span className="text-[10px] uppercase tracking-wide text-muted-foreground">
                        iCal
                      </span>
                    ) : c.access === "read" ? (
                      <span className="text-[10px] uppercase tracking-wide text-muted-foreground">
                        Lesen
                      </span>
                    ) : null}
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </CardContent>
    </Card>
  );
}
