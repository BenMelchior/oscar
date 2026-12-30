import { useEffect } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { fetchMyActiveMemberInternships } from '@/lib/api';
import { Loader2 } from 'lucide-react';

export function InternshipIndexPage() {
  const navigate = useNavigate();

  const { data: activeInternships = [], isLoading } = useQuery({
    queryKey: ['my-active-member-internships'],
    queryFn: fetchMyActiveMemberInternships,
  });

  const firstInternshipId = activeInternships[0]?.id;

  useEffect(() => {
    if (isLoading) return;
    if (firstInternshipId) {
      navigate({
        to: '/internship/my-internships/$memberInternshipId',
        params: { memberInternshipId: firstInternshipId },
        replace: true,
      });
      return;
    }
    navigate({ to: '/internship/requests', replace: true });
  }, [firstInternshipId, isLoading, navigate]);

  return (
    <div className="flex items-center justify-center gap-2 py-16 text-muted-foreground">
      <Loader2 className="h-5 w-5 animate-spin" />
      Wird geladen…
    </div>
  );
}
