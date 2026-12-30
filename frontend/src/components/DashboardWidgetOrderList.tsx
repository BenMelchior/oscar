import { useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';
import { GripVertical } from 'lucide-react';

import {
  moveWidget,
  OVERVIEW_DASHBOARD_WIDGET_LABELS,
  type OverviewDashboardWidget,
} from '@/lib/overview-dashboard';
import { cn } from '@/lib/utils';

interface DragState {
  fromIndex: number;
  targetIndex: number;
  startY: number;
  /** Vertical midpoints of every row, measured when the drag started. */
  midpoints: number[];
}

/**
 * Sortable list driven by pointer events on the grip handle, so it works with mouse, touch and
 * pen alike. Native HTML5 drag-and-drop never fires for touch input on mobile browsers.
 */
export function DashboardWidgetOrderList({
  widgets,
  onReorder,
}: {
  widgets: OverviewDashboardWidget[];
  onReorder: (next: OverviewDashboardWidget[]) => void;
}) {
  const rowRefs = useRef<(HTMLLIElement | null)[]>([]);
  const [drag, setDrag] = useState<DragState | null>(null);

  const displayed = drag ? moveWidget(widgets, drag.fromIndex, drag.targetIndex) : widgets;

  const handlePointerDown = (event: PointerEvent<HTMLButtonElement>, index: number) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    const midpoints = rowRefs.current.slice(0, widgets.length).map((row) => {
      const rect = row?.getBoundingClientRect();
      return rect ? rect.top + rect.height / 2 : 0;
    });
    setDrag({ fromIndex: index, targetIndex: index, startY: event.clientY, midpoints });
  };

  const handlePointerMove = (event: PointerEvent<HTMLButtonElement>) => {
    if (!drag) return;
    const draggedCenter = drag.midpoints[drag.fromIndex] + (event.clientY - drag.startY);
    const targetIndex = drag.midpoints.filter(
      (mid, i) => i !== drag.fromIndex && mid < draggedCenter
    ).length;
    if (targetIndex !== drag.targetIndex) setDrag({ ...drag, targetIndex });
  };

  const handlePointerUp = () => {
    if (!drag) return;
    if (drag.targetIndex !== drag.fromIndex) {
      onReorder(moveWidget(widgets, drag.fromIndex, drag.targetIndex));
    }
    setDrag(null);
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    const delta = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0;
    if (delta === 0) return;
    event.preventDefault();
    const target = index + delta;
    if (target < 0 || target >= widgets.length) return;
    onReorder(moveWidget(widgets, index, target));
  };

  const draggedId = drag ? widgets[drag.fromIndex]?.id : null;

  return (
    <ul className="divide-y divide-border rounded-lg border border-border bg-background">
      {displayed.map((widget, index) => {
        const label = OVERVIEW_DASHBOARD_WIDGET_LABELS[widget.id];
        return (
          <li
            key={widget.id}
            ref={(el) => {
              rowRefs.current[index] = el;
            }}
            className={cn(
              'flex items-center gap-2 px-2 py-1.5 transition-colors',
              draggedId === widget.id && 'bg-muted/60'
            )}
          >
            <button
              type="button"
              aria-label={`${label} verschieben`}
              onPointerDown={(event) => handlePointerDown(event, index)}
              onPointerMove={handlePointerMove}
              onPointerUp={handlePointerUp}
              onPointerCancel={() => setDrag(null)}
              onKeyDown={(event) => handleKeyDown(event, index)}
              className={cn(
                'flex h-9 w-9 shrink-0 touch-none items-center justify-center rounded-md text-muted-foreground hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
                drag ? 'cursor-grabbing' : 'cursor-grab'
              )}
            >
              <GripVertical className="h-4 w-4" aria-hidden />
            </button>
            <span className="flex-1 text-sm font-medium">{label}</span>
          </li>
        );
      })}
    </ul>
  );
}
