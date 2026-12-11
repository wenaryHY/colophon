import { useCallback, useEffect, useState, useRef } from 'react';
import { useNavigate, useSearchParams } from 'react-router-dom';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { apiData, API_PREFIX } from '../lib/api';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';
import { useAutoSaveDraft, type DraftData } from './useAutoSaveDraft';
import type { AdminPost, Category, Tag } from '../types';

type PageEditMode = 'editor' | 'custom_html';
type DraftFields = Omit<DraftData, 'savedAt'>;

function postDraftFields(post?: AdminPost, initialType: 'post' | 'page' = 'post'): DraftFields {
  return {
    title: post?.title ?? '',
    content: post?.content_md ?? '',
    contentHtml: post?.content_html ?? '',
    contentDocument: post?.content_document ?? undefined,
    excerpt: post?.excerpt ?? '',
    coverMediaId: post?.cover_media_id ?? '',
    customHtmlSource: post?.custom_html_source ?? undefined,
    contentType: post?.content_type ?? initialType,
    pageEditMode: post?.page_render_mode === 'custom_html' ? 'custom_html' : 'editor',
    categoryId: post?.category_id ?? '',
    tagIds: post?.tags?.map(tag => tag.id) ?? [],
  };
}

export function usePostEditor(id?: string) {
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();
  const requestedType = searchParams.get('type') === 'page' ? 'page' : 'post';
  const { t } = useI18n();
  const toast = useToast();
  const queryClient = useQueryClient();
  const isEdit = !!id;
  const [saving, setSaving] = useState(false);
  const [post, setPost] = useState<AdminPost | null>(null);

  // 表单字段
  const [title, setTitle] = useState('');
  const [userProvidedSlugOverride, setUserProvidedSlugOverride] = useState('');
  const [content, setContent] = useState('');
  const [contentHtml, setContentHtml] = useState('');
  const [contentDocument, setContentDocument] = useState<DraftFields['contentDocument']>();
  const [coverMediaId, setCoverMediaId] = useState('');
  const [customHtmlSource, setCustomHtmlSource] = useState<string>();
  const [excerpt, setExcerpt] = useState('');
  const [status, setStatus] = useState<'published' | 'draft'>('draft');
  const [categoryId, setCategoryId] = useState('');
  const [selectedTagIds, setSelectedTagIds] = useState<string[]>([]);
  const [contentType, setContentType] = useState<'post' | 'page'>('post');
  const [pageEditMode, setPageEditMode] = useState<PageEditMode>('editor');
  const [customHtmlFile, setCustomHtmlFile] = useState<File | null>(null);
  const [draftRecovery, setDraftRecovery] = useState<DraftData | null>(null);

  const [renderModeChoice, setRenderModeChoice] = useState<{ resolve: (mode: PageEditMode | null) => void } | null>(null);
  const [initialDraft, setInitialDraft] = useState<string | null>(null);
  const initialized = useRef(false);
  const form = { title, content, contentHtml, contentDocument, excerpt, coverMediaId, customHtmlSource, contentType, pageEditMode, categoryId, tagIds: selectedTagIds };
  const { restore, clear, isSaving: isAutoSaving, lastSavedAt } = useAutoSaveDraft(
    id,
    form,
    initialDraft !== null && !draftRecovery && JSON.stringify(form) !== initialDraft,
  );

  const { data: postData, isError: postError, refetch } = useQuery({
    queryKey: ['post', id],
    queryFn: () => apiData<AdminPost>(`${API_PREFIX}/admin/posts/${id}`),
    enabled: isEdit,
  });

  function applyDraft(fields: DraftFields) {
    setTitle(fields.title);
    setContent(fields.content);
    setContentHtml(fields.contentHtml);
    setContentDocument(fields.contentDocument);
    setExcerpt(fields.excerpt);
    setCoverMediaId(fields.coverMediaId ?? '');
    setCustomHtmlSource(fields.customHtmlSource);
    if (fields.contentType) setContentType(fields.contentType);
    if (fields.pageEditMode) setPageEditMode(fields.pageEditMode);
    setCategoryId(fields.categoryId);
    setSelectedTagIds(fields.tagIds);
  }

  const loadPost = useCallback((serverPost?: AdminPost) => {
    const fields = postDraftFields(serverPost, requestedType);
    applyDraft(fields);
    setPost(serverPost ?? null);
    setInitialDraft(JSON.stringify(fields));
    setStatus(serverPost?.status === 'published' ? 'published' : 'draft');
    setUserProvidedSlugOverride(serverPost?.slug ?? '');
    setCustomHtmlFile(null);
  }, [requestedType]);

  useEffect(() => {
    if (initialized.current || (isEdit && !postData)) return;
    initialized.current = true;
    loadPost(postData);
    setDraftRecovery(restore());
  }, [isEdit, postData, restore, loadPost]);

  function recoverDraft() {
    if (!draftRecovery) return;
    applyDraft({ ...draftRecovery, coverMediaId: draftRecovery.coverMediaId ?? post?.cover_media_id ?? '',
      customHtmlSource: draftRecovery.customHtmlSource ?? post?.custom_html_source ?? undefined });
    setDraftRecovery(null);
  }

  function discardDraft() {
    clear();
    setDraftRecovery(null);
  }

  async function reloadRevision() {
    const result = await refetch();
    if (result.isError || !result.data) {
      toast(t('loadFailed'), 'error');
      return;
    }
    discardDraft();
    loadPost(result.data);
  }

  // 加载分类
  const { data: categories = [] } = useQuery({
    queryKey: ['categories'],
    queryFn: () => apiData<Category[]>(`${API_PREFIX}/categories`),
  });

  // 加载标签
  const { data: tags = [] } = useQuery({
    queryKey: ['tags'],
    queryFn: () => apiData<Tag[]>(`${API_PREFIX}/tags`),
  });

  function toggleTag(tagId: string) {
    setSelectedTagIds((prev) =>
      prev.includes(tagId) ? prev.filter((item) => item !== tagId) : [...prev, tagId]
    );
  }

  async function handleSave(chosenRenderMode?: 'editor' | 'custom_html') {
    if (!title.trim()) { toast(t('titleRequired'), 'error'); return; }
    setSaving(true);
    try {
      const isPage = contentType === 'page';
      const inlineChanged = customHtmlSource !== undefined && customHtmlSource !== (post?.custom_html_source ?? undefined);
      const hasCustomHtml = !!(post?.custom_html_path || customHtmlFile || customHtmlSource?.trim());
      if (isPage && pageEditMode === 'custom_html' && (!hasCustomHtml || (inlineChanged && !customHtmlSource?.trim() && !customHtmlFile))) {
        toast(t('htmlSourceRequired'), 'error');
        return;
      }
      const hasMdContent = !!content.trim();

      // 确定渲染模式
      let renderMode: 'editor' | 'custom_html' = 'editor';
      if (isPage) {
        if (pageEditMode === 'custom_html' && hasCustomHtml) {
          renderMode = 'custom_html';
        } else if (hasCustomHtml && hasMdContent) {
          if (chosenRenderMode) {
            renderMode = chosenRenderMode;
          } else {
            setSaving(false);
            const mode = await new Promise<PageEditMode | null>((resolve) => {
              setRenderModeChoice({ resolve });
            });
            setRenderModeChoice(null);
            if (!mode) return;
            setSaving(true);
            renderMode = mode;
          }
        } else if (hasCustomHtml) {
          renderMode = 'custom_html';
        } else {
          renderMode = 'editor';
        }
      }

      const body: Record<string, unknown> = {
        title: title.trim(),
        cover_media_id: coverMediaId || (post?.cover_media_id ? '' : undefined),
        excerpt: excerpt.trim() || null,
        content_md: content,
        content_html: contentHtml || undefined,
        content_document: contentType === 'post' ? contentDocument : undefined,
        status,
        visibility: 'public',
        category_id: categoryId || null,
        content_type: contentType,
        allow_comment: contentType === 'post',
        pinned: false,
        page_render_mode: isPage && postData?.page_render_mode === 'sections' && !customHtmlFile && !inlineChanged && pageEditMode !== 'custom_html'
          ? 'sections'
          : renderMode,
      };

      const trimmedSlugOverride = userProvidedSlugOverride.trim();
      if (trimmedSlugOverride) {
        body.slug = trimmedSlugOverride;
      }

      if (contentType === 'post') {
        body.tag_ids = selectedTagIds;
      }

      if (post?.custom_html_path && !customHtmlFile) {
        body.custom_html_path = post.custom_html_path;
      }

      const htmlFile = customHtmlFile ?? (inlineChanged && customHtmlSource?.trim()
        ? new File([customHtmlSource], 'index.html', { type: 'text/html' }) : null);
      if (isPage && htmlFile && renderMode === 'custom_html') {
        const upload = new FormData();
        upload.append('file', htmlFile);
        // Stage a new version so a failed post update leaves the old page intact.
        upload.append('slug', Array.from(crypto.getRandomValues(new Uint8Array(16)), byte => byte.toString(16).padStart(2, '0')).join(''));
        const result = await apiData<{ custom_html_path: string }>(`${API_PREFIX}/admin/pages/upload`, {
          method: 'POST', body: upload,
        });
        body.custom_html_path = result.custom_html_path;
      }
      if (isEdit && post?.id) {
        await apiData(`${API_PREFIX}/admin/posts/${post.id}`, { method: 'PATCH', body: JSON.stringify(body) });
      } else {
        await apiData(`${API_PREFIX}/admin/posts`, { method: 'POST', body: JSON.stringify(body) });
      }

      toast(t('saveSuccess'), 'success');
      queryClient.invalidateQueries({ queryKey: ['posts'] });
      if (id) queryClient.invalidateQueries({ queryKey: ['post', id] });
      if (!draftRecovery) clear();
      navigate('/posts');
    } catch (error) {
      toast(error instanceof Error ? error.message : t('saveFailed'), 'error');
    } finally {
      setSaving(false);
    }
  }


  return {
    isEdit, saving, post, title, setTitle, userProvidedSlugOverride, setUserProvidedSlugOverride,
    content, setContent, setContentHtml, contentDocument, setContentDocument, excerpt, setExcerpt, status, setStatus,
    categoryId, setCategoryId, selectedTagIds, toggleTag, contentType, setContentType,
    pageEditMode, setPageEditMode, customHtmlFile, setCustomHtmlFile, renderModeChoice,
    draftRecovery, recoverDraft, discardDraft, isAutoSaving, lastSavedAt, categories, tags,
    coverMediaId, setCoverMediaId, customHtmlSource, setCustomHtmlSource,
    handleSave, reloadRevision, postError: postError && !post,
    postLoading: isEdit && !postError && initialDraft === null,
  };
}
