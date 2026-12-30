export const INTERVENTION_PIE_COLORS = [
  '#3b82f6',
  '#22c55e',
  '#f59e0b',
  '#ef4444',
  '#8b5cf6',
  '#06b6d4',
  '#ec4899',
  '#84cc16',
  '#f97316',
  '#6366f1',
  '#14b8a6',
  '#a855f7',
  '#eab308',
  '#64748b',
] as const;

export interface InterventionPieSlice {
  id: string;
  label: string;
  sublabel: string | null;
  value: number;
  percentage: number;
  color: string;
  startAngle: number;
  endAngle: number;
}

export function buildInterventionPieSlices(
  units: Array<{ unitId: string; unitName: string; entityName: string | null; count: number }>
): InterventionPieSlice[] {
  const active = units.filter((u) => u.count > 0);
  const total = active.reduce((sum, u) => sum + u.count, 0);
  if (total === 0) return [];

  let cursor = 0;
  return active.map((unit, index) => {
    const sweep = (unit.count / total) * 360;
    const slice: InterventionPieSlice = {
      id: unit.unitId,
      label: unit.unitName,
      sublabel: unit.entityName,
      value: unit.count,
      percentage: (unit.count / total) * 100,
      color: INTERVENTION_PIE_COLORS[index % INTERVENTION_PIE_COLORS.length],
      startAngle: cursor,
      endAngle: cursor + sweep,
    };
    cursor += sweep;
    return slice;
  });
}

export function polarToCartesian(cx: number, cy: number, radius: number, angleDeg: number) {
  const angleRad = ((angleDeg - 90) * Math.PI) / 180;
  return {
    x: cx + radius * Math.cos(angleRad),
    y: cy + radius * Math.sin(angleRad),
  };
}

export function describePieSlice(
  cx: number,
  cy: number,
  radius: number,
  startAngle: number,
  endAngle: number
): string {
  if (endAngle - startAngle >= 359.999) {
    return `M ${cx - radius} ${cy} A ${radius} ${radius} 0 1 1 ${cx + radius} ${cy} A ${radius} ${radius} 0 1 1 ${cx - radius} ${cy} Z`;
  }
  const start = polarToCartesian(cx, cy, radius, endAngle);
  const end = polarToCartesian(cx, cy, radius, startAngle);
  const largeArc = endAngle - startAngle > 180 ? 1 : 0;
  return `M ${cx} ${cy} L ${start.x} ${start.y} A ${radius} ${radius} 0 ${largeArc} 0 ${end.x} ${end.y} Z`;
}

export function formatPiePercentage(value: number): string {
  return new Intl.NumberFormat('de-DE', {
    minimumFractionDigits: value >= 10 ? 0 : 1,
    maximumFractionDigits: 1,
  }).format(value);
}
