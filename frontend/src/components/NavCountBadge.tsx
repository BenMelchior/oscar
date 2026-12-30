import { cn } from '@/lib/utils';

export function NavCountBadge({
  count,
  className,
}: {
  count: number;
  className?: string;
}) {
  if (count <= 0) return null;

  return (
    <span
      className={cn(
        'ml-auto flex h-5 min-w-5 shrink-0 items-center justify-center rounded-full bg-destructive px-1.5 text-[0.65rem] font-semibold leading-none tabular-nums text-destructive-foreground',
        className
      )}
      aria-label={`${count} offen`}
    >
      {count > 99 ? '99+' : count}
    </span>
  );
}
