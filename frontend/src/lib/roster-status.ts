// Green/red are darker than the success/destructive tokens: white text on those stays under
// 4.5:1 (green drops to 2.2:1 in dark mode).
// Every text color is repeated with `dark:`: these classes go onto <Badge>, whose default variant
// sets `dark:text-blue-300`, and tailwind-merge only replaces a class with the same modifier.
// Without the repeat the badge text turns light blue in dark mode (unreadable on the warning fill).
export const ROSTER_STATUS_STYLES: Record<
  string,
  { badgeClass: string }
> = {
  COMPLETE: {
    badgeClass: 'bg-emerald-700 text-white dark:text-white',
  },
  PARTIAL: {
    badgeClass: 'bg-info text-info-foreground dark:text-info-foreground',
  },
  DEGRADED: {
    badgeClass: 'bg-primary text-primary-foreground dark:text-primary-foreground',
  },
  INCOMPLETE: {
    badgeClass: 'bg-warning text-warning-foreground dark:text-warning-foreground',
  },
  EMPTY: {
    badgeClass: 'bg-red-700 text-white dark:text-white',
  },
};

export function getStatusLabel(status: string): string {
  const labels: Record<string, string> = {
    COMPLETE: 'Complet',
    DEGRADED: 'Dégradé',
    PARTIAL: 'Partiel',
    INCOMPLETE: 'Incomplet',
    EMPTY: 'Vide',
  };
  return labels[status] ?? status;
}

export function getStatusStyle(status: string) {
  return ROSTER_STATUS_STYLES[status] ?? ROSTER_STATUS_STYLES.EMPTY;
}
