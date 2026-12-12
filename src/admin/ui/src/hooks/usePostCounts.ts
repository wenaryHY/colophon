import { useQuery } from '@tanstack/react-query';
import type { components } from '../api/schema';
import { apiData } from '../lib/api';

export function usePostCounts(group: components['schemas']['GroupBy']) {
  return useQuery({
    queryKey: ['post-counts', group],
    queryFn: () => apiData<components['schemas']['PostCounts']>(`/admin/insights/counts?group=${group}`),
    staleTime: 0,
    select: data => data.counts,
  });
}
