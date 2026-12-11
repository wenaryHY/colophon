import { useCallback, useEffect, useState, useRef } from 'react';
import { useNavigate } from 'react-router-dom';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { apiData, API, API_PREFIX } from '../lib/api';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';
import { useAutoSaveDraft, type DraftData } from './useAutoSaveDraft';
import type { AdminPost, Category, Tag } from '../types';

type PageEditMode = 'editor' | 'custom_html';
type DraftFields = Omit<DraftData, 'savedAt'>;

function postDraftFields(post?: AdminPost): DraftFields {
  return {
    title: post?.title ?? '',
    content: post?.content_md ?? '',
    contentHtml: post?.content_html ?? '',
    contentDocument: post?.content_document ?? undefined,
    excerpt: post?.excerpt ?? '',
    categoryId: post?.category_id ?? '',
    tagIds: post?.tags?.map(tag => tag.id) ?? [],
  };
}

export function usePostEditor(id?: string) {
  const navigate = useNavigate();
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
  const form = { title, content, contentHtml, contentDocument, excerpt, categoryId, tagIds: selectedTagIds };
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
    setCategoryId(fields.categoryId);
    setSelectedTagIds(fields.tagIds);
  }

  const loadPost = useCallback((serverPost?: AdminPost) => {
    const fields = postDraftFields(serverPost);
    applyDraft(fields);
    setPost(serverPost ?? null);
    setInitialDraft(JSON.stringify(fields));
    setStatus(serverPost?.status === 'published' ? 'published' : 'draft');
    setContentType(serverPost?.content_type ?? 'post');
    setPageEditMode(serverPost?.page_render_mode === 'custom_html' ? 'custom_html' : 'editor');
    setUserProvidedSlugOverride(serverPost?.slug ?? '');
    setCustomHtmlFile(null);
  }, []);

  useEffect(() => {
    if (initialized.current || (isEdit && !postData)) return;
    initialized.current = true;
    loadPost(postData);
    setDraftRecovery(restore());
  }, [isEdit, postData, restore, loadPost]);

  function recoverDraft() {
    if (!draftRecovery) return;
    applyDraft(draftRecovery);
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
      const hasCustomHtml = !!(post?.custom_html_path || customHtmlFile);
      const hasMdContent = !!content.trim();

      // 确定渲染模式
      let renderMode: 'editor' | 'custom_html' = 'editor';
      if (isPage) {
        if (hasCustomHtml && hasMdContent) {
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
        page_render_mode: isPage && postData?.page_render_mode === 'sections' && !customHtmlFile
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

      if (isEdit && post?.id) {
        await apiData(`${API_PREFIX}/admin/posts/${post.id}`, { method: 'PATCH', body: JSON.stringify(body) });
      } else {
        await apiData(`${API_PREFIX}/admin/posts`, { method: 'POST', body: JSON.stringify(body) });
      }

      // 上传自定义HTML
      if (isPage && customHtmlFile) {
        const slug = post?.slug || title.trim().toLowerCase().replace(/[^a-z0-9\u4e00-\u9fff]+/g, '-').replace(/^-|-$/g, '');
        const fd = new FormData();
        fd.append('file', customHtmlFile);
        fd.append('slug', slug);
        const uploadRes = await fetch(`${API}${API_PREFIX}/admin/pages/upload`, {
          method: 'POST',
          body: fd,
          credentials: 'include',
        }).then(r => r.json());

        if (uploadRes.code !== 0) throw new Error(uploadRes.message || '上传失败');

        const postId = post?.id;
        if (postId) {
          await apiData(`${API_PREFIX}/admin/posts/${postId}`, {
            method: 'PATCH',
            body: JSON.stringify({
              custom_html_path: uploadRes.data.custom_html_path,
              page_render_mode: renderMode,
            }),
          });
        }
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
    handleSave, reloadRevision, postError: postError && !post,
    postLoading: isEdit && !postError && initialDraft === null,
  };
}
