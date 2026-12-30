import { Badge } from '@/components/ui/badge';
import type { RosterAssignment } from '@/lib/api';
import { cn } from '@/lib/utils';

type InterventionShiftMembersProps = {
  members: RosterAssignment[];
  highlightHandle?: string | null;
  className?: string;
  size?: 'default' | 'large';
};

export function InterventionShiftMembers({
  members,
  highlightHandle,
  className,
  size = 'default',
}: InterventionShiftMembersProps) {
  if (members.length === 0) return null;

  const sorted = [...members].sort((a, b) => a.positionOrder - b.positionOrder);
  const labelClass = size === 'large' ? 'text-sm' : 'text-xs';
  const badgeClass = size === 'large' ? 'text-sm' : 'text-xs';

  return (
    <div className={cn('mt-2 flex flex-wrap gap-x-3 gap-y-1.5', className)}>
      {sorted.map((member) => {
        const label = member.userHandle ?? member.userDisplayName.trim();
        const highlighted =
          !!highlightHandle &&
          !!member.userHandle &&
          member.userHandle.toUpperCase() === highlightHandle.toUpperCase();

        return (
          <span
            key={`${member.positionName}-${member.userId ?? 'empty'}`}
            className={cn('inline-flex items-center gap-1.5 text-muted-foreground', labelClass)}
          >
            <span className="font-medium text-foreground/75">{member.positionName}</span>
            {label ? (
              <Badge
                variant={highlighted ? 'default' : 'secondary'}
                className={cn(badgeClass, 'font-normal')}
              >
                {member.userHandle ?? member.userDisplayName}
              </Badge>
            ) : (
              <span className="italic text-muted-foreground/70">Libre</span>
            )}
          </span>
        );
      })}
    </div>
  );
}
