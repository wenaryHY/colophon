import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { apiData, API_PREFIX } from '../lib/api';
import type { MediaItem } from '../types';
import { MediaPicker } from './MediaPicker';
import { Link } from 'react-router-dom';
import { useI18n } from '../i18n';
import { generateSlugPreviewFromTitle } from '../lib/utils';
import type { usePostEditor } from '../hooks/usePostEditor';
import { Button } from './Button';
import { IconClock, IconExternalLink } from './Icons';
import { Input } from './Input';
import { Select, SelectItem } from './Select';
import { SlotRenderer } from './SlotRenderer';
import { Textarea } from './Textarea';

type EditorState = ReturnType<typeof usePostEditor>;

export function EditorProperties({ editor, id, openRevisions }: {
  editor: EditorState;
  id?: string;
  openRevisions: () => void;
}) {
  const { t, format, lang } = useI18n();
  const { title, excerpt, setExcerpt, status, setStatus, userProvidedSlugOverride, setUserProvidedSlugOverride,
    categoryId, setCategoryId, categories, tags, selectedTagIds, toggleTag,
    contentType, pageEditMode, setPageEditMode, post } = editor;

  const [coverOpen, setCoverOpen] = useState(false);
  const zh = lang === 'zh';
  const { coverMediaId, setCoverMediaId } = editor;
  const { data: cover } = useQuery({
    queryKey: ['editor-cover', coverMediaId],
    queryFn: () => apiData<MediaItem>(`${API_PREFIX}/admin/media/${coverMediaId}`),
    enabled: Boolean(coverMediaId),
  });
  const coverLabel = zh ? '文章封面' : 'Article cover';
  return (
    <div className="document-properties-fields">
      <section className="document-property-group">
        <h3>{t('publishSettings')}</h3>
        <Select label={t('statusLabel')} value={status} onChange={event => setStatus(event.target.value as typeof status)}>
          <SelectItem value="draft">{t('draftOption')}</SelectItem>
          <SelectItem value="published">{t('publishedOption')}</SelectItem>
        </Select>
        <Input id="document-slug" label={t('postSlugLabel')} placeholder={generateSlugPreviewFromTitle(title)}
          value={userProvidedSlugOverride} onChange={event => setUserProvidedSlugOverride(event.target.value)} />
        <p className="document-property-hint">{t('postSlugAutoHint')}</p>
      </section>

      <section className="document-property-group">
        <h3>{t('categoryAndTags')}</h3>
        <Select label={t('categoryLabel')} value={categoryId || '__none__'}
          onChange={event => setCategoryId(event.target.value === '__none__' ? '' : event.target.value)}>
          <SelectItem value="__none__">{t('noCategory')}</SelectItem>
          {categories.map(category => <SelectItem key={category.id} value={category.id}>{category.name}</SelectItem>)}
        </Select>
        {contentType === 'post' && (
          <div className="document-tags">
            {tags.map(tag => (
              <button type="button" key={tag.id} aria-pressed={selectedTagIds.includes(tag.id)}
                onClick={() => toggleTag(tag.id)}>{tag.name}</button>
            ))}
            {tags.length === 0 && <p className="document-property-hint">{t('noTagsAvailable')}</p>}
          </div>
        )}
        <Textarea id="document-excerpt" label={t('excerptLabel')} rows={3} placeholder={t('excerptPlaceholder')} value={excerpt}
          onChange={event => setExcerpt(event.target.value)} />
      </section>

      {contentType === 'post' && (
        <section className="document-property-group">
          <h3>{coverLabel}</h3>
          {cover && <img className="document-cover-preview" src={cover.public_url} alt="" />}
          <Button variant="ghost" onClick={() => setCoverOpen(true)}>
            {coverMediaId ? (zh ? '更换封面' : 'Change cover') : (zh ? '选择封面' : 'Choose cover')}
          </Button>
          {coverMediaId && <Button variant="ghost" onClick={() => setCoverMediaId('')}>{t('remove')}</Button>}
          {coverOpen && <MediaPicker open onClose={() => setCoverOpen(false)} onSelectImage={image => setCoverMediaId(image.id)} />}
        </section>
      )}
      {contentType === 'page' && (
        <section className="document-property-group">
          <h3>{t('pageDisplayContent')}</h3>
          <div className="document-segment">
            <button type="button" aria-pressed={pageEditMode === 'editor'} onClick={() => setPageEditMode('editor')}>
              {t('markdownEditor')}
            </button>
            <button type="button" aria-pressed={pageEditMode === 'custom_html'} onClick={() => setPageEditMode('custom_html')}>
              {t('customHtml')}
            </button>
          </div>
          {post?.page_render_mode && (
            <p className="document-property-hint">{format('currentFrontDisplay', {
              mode: post.page_render_mode === 'sections' ? t('pageLayout')
                : post.page_render_mode === 'custom_html' ? t('customHtml') : t('markdownEditor'),
            })}</p>
          )}
          {id && (
            <Link className="document-property-link" to={`/themes/page-layout/${id}`} target="_blank" rel="noopener">
              <IconExternalLink /> {t('pageLayout')}
            </Link>
          )}
        </section>
      )}

      {id && (
        <Button variant="ghost" onClick={openRevisions}>
          <IconClock size={16} /> {t('revisionHistory')}
        </Button>
      )}
      <SlotRenderer target="post_editor.sidebar" context={id ? { post_id: id } : undefined} />
    </div>
  );
}
