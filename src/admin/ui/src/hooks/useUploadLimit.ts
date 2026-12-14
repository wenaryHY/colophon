import { useQuery } from '@tanstack/react-query';
import { API_PREFIX, apiData } from '../lib/api';
import type { Setting } from '../types';
import { useI18n } from '../i18n';

export function useUploadLimit(enabled = true) {
  const { t } = useI18n();
  const { data } = useQuery({
    queryKey: ['settings'],
    queryFn: () => apiData<Setting[]>(API_PREFIX + '/admin/settings'),
    enabled,
  });
  const mb = Number(data?.find(item => item.key === 'max_upload_size_mb')?.value);
  return {
    hint: Number.isFinite(mb) ? `${t('uploadLimit')} ${mb} MB` : '',
    tooLarge: (file: File) => file.size > mb * 1024 * 1024,
  };
}
