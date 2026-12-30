import { useMemo } from 'react';
import { useQuery } from '@tanstack/react-query';
import { fetchInternshipRequests } from '@/lib/api';
import { fetchMe } from '@/lib/auth';
import {
  INTERNSHIP_PRECEPTOR_PERMISSION,
  INTERNSHIP_SHIFT_COMPANION_PERMISSION,
  INTERNSHIP_REQUESTS_READ_ALL_PERMISSION,
} from '@/lib/route-guards';

function useEvaluationRequestAccess(enabled = true) {
  const { data: user } = useQuery({
    queryKey: ['me'],
    queryFn: fetchMe,
    enabled,
  });

  const canViewTrainingEvaluations =
    (user?.permissions?.includes(INTERNSHIP_PRECEPTOR_PERMISSION) ||
      user?.permissions?.includes(INTERNSHIP_SHIFT_COMPANION_PERMISSION) ||
      user?.permissions?.includes(INTERNSHIP_REQUESTS_READ_ALL_PERMISSION)) ??
    false;

  return {
    canViewTrainingEvaluations,
    shouldFetch: enabled && canViewTrainingEvaluations,
    listAs: 'training' as const,
  };
}

/** Pending evaluation requests for the Lehrrettungswache Bewertungen nav badge. */
export function usePendingEvaluationRequestCount(enabled = true) {
  const { shouldFetch, listAs } = useEvaluationRequestAccess(enabled);

  const { data: requests = [] } = useQuery({
    queryKey: ['internship-requests', listAs],
    queryFn: () => fetchInternshipRequests(listAs),
    enabled: shouldFetch,
  });

  const count = useMemo(
    () => requests.filter((request) => request.status === 'pending').length,
    [requests]
  );

  return { count, shouldFetch };
}

/** Pending requests awaiting preceptor action (not the trainee's own outgoing requests). */
export function useOpenInternshipRequestCount(enabled = true) {
  const { shouldFetch, listAs } = useEvaluationRequestAccess(enabled);

  const { data: requests = [] } = useQuery({
    queryKey: ['internship-requests', listAs],
    queryFn: () => fetchInternshipRequests(listAs),
    enabled: shouldFetch,
  });

  const pendingRequests = useMemo(
    () => requests.filter((request) => request.status === 'pending'),
    [requests]
  );

  return {
    count: pendingRequests.length,
    pendingRequests,
  };
}
