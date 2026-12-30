import { Label } from '@/components/ui/label';
import {
  KIOSK_CALENDAR_COLOR_PRESETS,
  KIOSK_CALENDAR_ICON_IDS,
  KIOSK_CALENDAR_ICON_LABELS,
  normalizeKioskCalendarColor,
} from '@/lib/kiosk-calendar-appearance';
import { KioskCalendarIcon, normalizeKioskCalendarIcon } from '@/components/KioskCalendarIcon';
import { cn } from '@/lib/utils';

export function KioskCalendarAppearancePicker({
  color,
  icon,
  onColorChange,
  onIconChange,
}: {
  color: string;
  icon: string;
  onColorChange: (color: string) => void;
  onIconChange: (icon: string) => void;
}) {
  const normalizedColor = normalizeKioskCalendarColor(color);
  const normalizedIcon = normalizeKioskCalendarIcon(icon);

  return (
    <div className="space-y-4">
      <div>
        <Label>Farbe</Label>
        <div className="mt-2 flex flex-wrap gap-2">
          {KIOSK_CALENDAR_COLOR_PRESETS.map((preset) => (
            <button
              key={preset}
              type="button"
              title={preset}
              aria-label={`Farbe ${preset}`}
              className={cn(
                'h-8 w-8 rounded-full border-2 transition-transform hover:scale-110',
                normalizedColor.toLowerCase() === preset.toLowerCase()
                  ? 'border-foreground ring-2 ring-ring ring-offset-2 ring-offset-background'
                  : 'border-transparent'
              )}
              style={{ backgroundColor: preset }}
              onClick={() => onColorChange(preset)}
            />
          ))}
        </div>
        <div className="mt-2 flex items-center gap-2">
          <input
            type="color"
            value={normalizedColor}
            onChange={(e) => onColorChange(e.target.value)}
            className="h-9 w-12 cursor-pointer rounded border border-border bg-transparent p-0.5"
            aria-label="Eigene Farbe"
          />
          <span className="font-mono text-xs text-muted-foreground">{normalizedColor}</span>
        </div>
      </div>
      <div>
        <Label>Symbol</Label>
        <div className="mt-2 grid grid-cols-6 gap-2 sm:grid-cols-8">
          {KIOSK_CALENDAR_ICON_IDS.map((id) => (
            <button
              key={id}
              type="button"
              title={KIOSK_CALENDAR_ICON_LABELS[id]}
              aria-label={KIOSK_CALENDAR_ICON_LABELS[id]}
              className={cn(
                'flex h-9 w-9 items-center justify-center rounded-md border transition-colors',
                normalizedIcon === id
                  ? 'border-primary bg-primary/15 text-primary'
                  : 'border-border bg-card text-muted-foreground hover:bg-muted/60 hover:text-foreground'
              )}
              onClick={() => onIconChange(id)}
            >
              <KioskCalendarIcon icon={id} className="h-4 w-4" />
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
