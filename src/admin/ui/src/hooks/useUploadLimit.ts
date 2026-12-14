import { useQuery } from '@tanstack/react-query';
import { API_PREFIX, apiData } from '../lib/api';
import type { Setting } from '../types';
import { useI18n } from '../i18n';

export const imageTypes = ['png', 'jpeg', 'webp', 'gif', 'svg'];
export const uploadFormats = [...imageTypes, 'mp4', 'webm', 'mp3', 'wav', 'ogg', 'm4a', 'pdf', 'zip', 'txt', 'md'];

export function uploadPolicy(settings: Setting[], imagesOnly: boolean) {
  const values = Object.fromEntries(settings.map(s => [s.key, s.value]));
  const all = values.media_allow_all === 'true';
  const selected = (values.media_allowed_types ?? '').split(',').filter(Boolean);
  const formats = imagesOnly ? imageTypes.filter(ext => all || selected.includes(ext)) : selected;
  const extensions = formats.flatMap(ext => ext === 'jpeg' ? ['jpg', 'jpeg'] : [ext]);
  const unrestricted = all && !imagesOnly;
  return {
    accept: unrestricted ? undefined : extensions.map(ext => '.' + ext).join(','),
    label: unrestricted ? undefined : extensions.join(' / ').toUpperCase(),
    allows: (name: string) => unrestricted || (name.lastIndexOf('.') > 0 && extensions.includes(name.slice(name.lastIndexOf('.') + 1).toLowerCase())),
  };
}

export function useUploadLimit(enabled = true, imagesOnly = false) {
  const { t } = useI18n();
  const { data } = useQuery({
    queryKey: ['settings'],
    queryFn: () => apiData<Setting[]>(API_PREFIX + '/admin/settings'),
    enabled,
  });
  const mb = Number(data?.find(item => item.key === 'max_upload_size_mb')?.value);
  const policy = uploadPolicy(data ?? [], imagesOnly);
  return {
    accept: policy.accept,
    types: policy.label === undefined ? t('allowAllTypes') : policy.label || t('noTypesEnabled'),
    hint: Number.isFinite(mb) ? `${t('uploadLimit')} ${mb} MB` : '',
    error(file: File) {
      if (!data || !policy.allows(file.name)) return t('typeNotAllowed');
      return file.size > mb * 1024 * 1024 ? `${t('uploadLimit')} ${mb} MB` : '';
    },
  };
}
