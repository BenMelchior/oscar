import { Outlet, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useEffect } from 'react';
import { AppLayout } from '@/components/AppLayout';
import { PageHeader } from '@/components/PageHeader';
import { fetchMe } from '@/lib/auth';
import { fetchMyActiveMemberInternships } from '@/lib/api';
import { INTERNSHIP_PRECEPTOR_PERMISSION } from '@/lib/route-guards';
import { Loader2 } from 'lucide-react';

export function InternshipLayout() {
  const navigate = useNavigate();
  const { data: user, isLoading: userLoading } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
  });

  const isTrainee = user?.permissions?.includes('internship_requests:self') ?? false;
  const isPreceptor = user?.permissions?.includes(INTERNSHIP_PRECEPTOR_PERMISSION) ?? false;

  const { data: activeInternships = [], isLoading: internshipsLoading } = useQuery({
    queryKey: ['my-active-member-internships'],
    queryFn: fetchMyActiveMemberInternships,
    enabled: isTrainee,
  });

  const hasActiveInternship = activeInternships.length > 0;
  const canAccessInternship = hasActiveInternship || isPreceptor;

  useEffect(() => {
    if (!userLoading && !internshipsLoading && user && !canAccessInternship) {
      navigate({ to: '/' });
    }
  }, [user, userLoading, internshipsLoading, canAccessInternship, navigate]);

  if (userLoading || internshipsLoading || !user || !canAccessInternship) {
    return (
      <AppLayout>
        <div className="flex items-center justify-center gap-2 py-24 text-muted-foreground">
          <Loader2 className="h-5 w-5 animate-spin" />
          Wird geladen…
        </div>
      </AppLayout>
    );
  }

  return (
    <AppLayout>
      <div className="space-y-8">
        <PageHeader title="Praktikum" />
        <Outlet />
      </div>
    </AppLayout>
  );
}
