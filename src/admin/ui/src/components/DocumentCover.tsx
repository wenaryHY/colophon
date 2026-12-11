import { useState } from 'react';
import { useI18n } from '../i18n';
import { IconImage } from './Icons';
import { MediaPicker } from './MediaPicker';
import { useQuery } from '@tanstack/react-query';
import { apiData, API_PREFIX } from '../lib/api';
import type { MediaItem } from '../types';

export function DocumentCover({ mediaId, onChange }: { mediaId: string; onChange: (id: string) => void }) {
  const [open, setOpen] = useState(false);
  const { lang } = useI18n();
  const { data } = useQuery({
    queryKey: ['editor-cover', mediaId],
    queryFn: () => apiData<MediaItem>(`${API_PREFIX}/admin/media/${mediaId}`),
    enabled: Boolean(mediaId),
  });

  if (!data) return null;
  return (
    <div className="document-cover">
      <img className="document-cover-preview" src={data.public_url} alt="" />
      <button type="button" className="document-cover-action" onClick={() => setOpen(true)}>
        <IconImage size={16} /> {lang === 'zh' ? '更换封面' : 'Change cover'}
      </button>
      {open && <MediaPicker open onClose={() => setOpen(false)} onSelectImage={image => onChange(image.id)} />}
    </div>
  );
}
