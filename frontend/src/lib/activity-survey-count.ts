import { useQuery } from '@tanstack/react-query';
import { activityKeys, fetchMyOpenSurveys, type OpenSurveyItem } from '@/lib/activities-api';

/** Open attendance surveys of the signed-in user's groups (nav badge + dashboard widget). */
export function useOpenSurveys(enabled = true) {
  const query = useQuery({
    queryKey: activityKeys.mySurveys,
    queryFn: fetchMyOpenSurveys,
    enabled,
    staleTime: 60_000,
  });
  const surveys: OpenSurveyItem[] = query.data ?? [];
  const unansweredCount = surveys.filter((s) => s.myState === null).length;
  return {
    surveys,
    count: surveys.length,
    unansweredCount,
    isLoading: query.isLoading,
    error: query.error,
  };
}
