import { useEffect, useMemo, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router-dom';
import { useQuery, useMutation } from '@tanstack/react-query';
import { apiData, API_PREFIX, paginationPages, getQueryClient } from '../lib/api';
import { SlotRenderer } from '../components/SlotRenderer';
import type { components } from '../api/schema';
import type { Category, PaginatedResponse, Setting } from '../types';
import { PageHeader } from '../components/PageHeader';
import { CollectionBar } from '../components/CollectionBar';
import { Button } from '../components/Button';
import { StatusBadge } from '../components/StatusBadge';
import { Pagination } from '../components/Pagination';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { PostsSkeleton } from '../components/Skeleton';
import { IconFileText, IconPlus, IconEye, IconTrash2, IconSearch } from '../components/Icons';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';

interface DeleteTarget { id: string; title: string; }
type ContentTypeTab = 'post' | 'page';

function formatDate(dateStr: string | null | undefined): string {
  return dateStr?.slice(0, 10) || '—';
}

function buildPublicUrl(siteUrl: string, slug: string, contentType: 'post' | 'page') {
  const base = (siteUrl || window.location.origin).replace(/\/$/, '');
  const path = `/${contentType === 'page' ? 'pages' : 'posts'}/${slug}`;
  return `${base}${path}`;
}

function PostEmptyState({ t }: { t: (key: string) => string }) {
  return (
    <div style={{ padding: '64px 16px', textAlign: 'center' }}>
      <div style={{
        width: '72px', height: '72px', margin: '0 auto 18px',
        borderRadius: '18px',
        background: 'var(--md-primary-container)',
        display: 'flex', alignItems: 'center', justifyContent: 'center',
      }}>
        <IconFileText size={30} style={{ color: 'var(--md-on-primary-container)' }} />
      </div>
      <h3 style={{ fontSize: '16px', fontWeight: 700, color: 'var(--md-on-surface)', marginBottom: '6px' }}>{t('noPosts')}</h3>
      <p style={{ fontSize: '13.5px', color: 'var(--md-outline)', maxWidth: '240px', margin: '0 auto', lineHeight: 1.65 }}>
        {t('noPostsHint')}
      </p>
    </div>
  );
}

/* ═════════════ 主组件 ═════════════ */
export default function Posts() {
  const { t, format, lang } = useI18n();
  const toast = useToast();
  const [params, setParams] = useSearchParams();
  const categoryId = params.get('category_id') ?? '';
  const statusParam = params.get('status');
  const status = statusParam === 'published' || statusParam === 'draft' ? statusParam : '';
  const [page, setPage] = useState(1);
  const [keyword, setKeyword] = useState('');
  const [search, setSearch] = useState('');
  const [composing, setComposing] = useState(false);
  const navigate = useNavigate();

  const [deleteTarget, setDeleteTarget] = useState<DeleteTarget | null>(null);
  // 内容类型 Tab：文章 / 页面
  const [contentTypeTab, setContentTypeTab] = useState<ContentTypeTab>('post');

  // 批量操作状态
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [batchDeleteTarget, setBatchDeleteTarget] = useState(false);

  function filterBy(key: 'category_id' | 'status', value: string) {
    const next = new URLSearchParams(params);
    if (value) next.set(key, value);
    else next.delete(key);
    setParams(next);
    changePage(1);
  }

  function changePage(next: number) {
    setPage(next);
    setSelectedIds(new Set());
  }

  useEffect(() => {
    if (composing || keyword.trim() === search) return;
    const timer = window.setTimeout(() => {
      setSearch(keyword.trim());
      setPage(1);
      setSelectedIds(new Set());
    }, 240);
    return () => window.clearTimeout(timer);
  }, [keyword, composing, search]);

  // 获取文章列表
  const { data: postsPayload, isLoading, refetch: refetchPosts } = useQuery({
    queryKey: ['posts', { page, contentTypeTab, search, status, categoryId }],
    queryFn: () => {
      const params = new URLSearchParams({ page: String(page), page_size: '10', content_type: contentTypeTab });
      if (search) params.set('keyword', search);
      if (categoryId) params.set('category_id', categoryId);
      if (status) params.set('status', status);
      return apiData<PaginatedResponse<components['schemas']['AdminPostListItem']>>(`${API_PREFIX}/admin/posts?${params.toString()}`);
    },
  });

  // 获取分类与站点地址
  const { data: metaData, refetch: refetchMeta } = useQuery({
    queryKey: ['posts-meta'], staleTime: 0,
    queryFn: async () => {
      const [categoryData, settingData] = await Promise.all([
        apiData<Category[]>(`${API_PREFIX}/categories`),
        apiData<Setting[]>(`${API_PREFIX}/admin/settings`),
      ]);
      return { categories: categoryData, siteUrl: settingData.find((item) => item.key === 'site_url')?.value || '' };
    },
  });

  // WebSocket 重连后重新拉取数据
  useEffect(() => {
    const handler = () => {
      refetchPosts();
      refetchMeta();
    };
    window.addEventListener('colophon:ws_reconnected', handler);
    return () => window.removeEventListener('colophon:ws_reconnected', handler);
  }, [refetchPosts, refetchMeta]);

  const posts = useMemo(() => postsPayload?.items ?? [], [postsPayload]);
  const total = postsPayload?.pagination.total ?? 0;
  const pages = postsPayload ? paginationPages(postsPayload) : 1;
  const categories = metaData?.categories ?? [];
  const siteUrl = metaData?.siteUrl ?? '';

  const invalidatePosts = () => getQueryClient().invalidateQueries({ queryKey: ['posts'] });

  const [confirmPublish, setConfirmPublish] = useState(false);
  const publish = useMutation({
    mutationFn: async (ids: string[]) => {
      // Use the editor's save pipeline (revisions, plugins and Webhooks).
      // Serialize writes to SQLite and avoid a burst of publish events.
      const failed: string[] = [];
      for (const id of ids) {
        try {
          await apiData(`${API_PREFIX}/admin/posts/${id}`, {
            method: 'PATCH', body: JSON.stringify({ status: 'published' }),
          });
        } catch {
          failed.push(id);
        }
      }
      return failed;
    },
    onSuccess: async (failed, ids) => {
      const done = ids.length - failed.length;
      const message = lang === 'zh'
        ? `已发布 ${done} 篇${failed.length ? `，${failed.length} 篇未确认，请检查后重试` : ''}`
        : `${done} published${failed.length ? `, ${failed.length} unconfirmed. Check before retrying.` : ''}`;
      toast(message, failed.length ? 'error' : 'success');
      setSelectedIds(current => new Set([...current].filter(id => failed.includes(id))));
      if (status === 'draft' && page > 1 && done === posts.length) changePage(page - 1);
      await Promise.all([invalidatePosts(), ...['post', 'dashboard-posts'].map(key =>
        getQueryClient().invalidateQueries({ queryKey: [key] }))]);
    },
  });

  const deleteMutation = useMutation({
    mutationFn: (id: string) => apiData(`${API_PREFIX}/admin/posts/${id}`, { method: 'DELETE' }),
    onSuccess: (_, id) => {
      setSelectedIds(current => {
        const next = new Set(current);
        next.delete(id);
        return next;
      });
      toast(t('deleteSuccess'), 'success');
      setDeleteTarget(null);
      invalidatePosts();
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('deleteFailed'), 'error');
      setDeleteTarget(null);
    },
  });

  const batchDeleteMutation = useMutation({
    mutationFn: async (ids: string[]) => {
      await Promise.all(ids.map(id =>
        apiData(`${API_PREFIX}/admin/posts/${id}`, { method: 'DELETE' })
      ));
    },
    onSuccess: (_, ids) => {
      toast(format('batchDeletePostsSuccess', { count: ids.length }), 'success');
      setSelectedIds(new Set());
      setBatchDeleteTarget(false);
      invalidatePosts();
    },
    onError: (error) => {
      invalidatePosts();
      toast(error instanceof Error ? error.message : t('batchDeletePostsFailed'), 'error');
      setBatchDeleteTarget(false);
    },
  });

  function toggleSelectAll() {
    if (posts.length > 0 && posts.every(post => selectedIds.has(post.id))) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(posts.map(p => p.id)));
    }
  }

  function toggleSelect(id: string) {
    setSelectedIds(prev => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  const visibleSelection = posts.filter(post => selectedIds.has(post.id)).map(post => post.id);
  const draftIds = posts.filter(post => post.status === 'draft' && selectedIds.has(post.id)).map(post => post.id);
  const publishLabel = lang === 'zh' ? '批量发布' : 'Publish drafts';
  const selectionCount = visibleSelection.length;
  const searchLabel = lang === 'zh' ? '搜索内容' : 'Search content';

  return (
    <>
      <PageHeader
        title={t('postsTitle')}
        subtitle={isLoading ? undefined : format('postsCount', { count: total })}
        actions={<Button onClick={() => navigate(contentTypeTab === 'post' ? '/posts/new' : '/posts/new?type=page')}><IconPlus /> {contentTypeTab === 'post' ? t('newPost') : t('newPage')}</Button>}
      />
      <SlotRenderer target="dashboard.widget" />
      <div className="collection-filters">
        <label className="collection-search">
          <IconSearch aria-hidden="true" />
          <input type="search" aria-label={searchLabel} placeholder={searchLabel} value={keyword}
            onCompositionStart={() => setComposing(true)} onCompositionEnd={() => setComposing(false)}
            onChange={event => { setKeyword(event.target.value); setSelectedIds(new Set()); }} />
        </label>
        <div className="collection-segments" role="group" aria-label={lang === 'zh' ? '内容类型' : 'Content type'}>
          {(['post', 'page'] as const).map(type => (
            <button type="button" key={type} aria-pressed={contentTypeTab === type}
              onClick={() => { setContentTypeTab(type); changePage(1); }}>{t(type === 'post' ? 'postTab' : 'pageTab')}</button>
          ))}
        </div>
        <select className="collection-filter-select" value={categoryId}
          aria-label={lang === 'zh' ? '按分类筛选' : 'Filter by category'}
          onChange={event => filterBy('category_id', event.target.value)}>
          <option value="">{lang === 'zh' ? '全部分类' : 'All categories'}</option>
          {categories.map(c => <option key={c.id} value={c.id}>{c.name}</option>)}
        </select>
        <select className="collection-filter-select" aria-label={t('statusLabel')} value={status}
          onChange={event => filterBy('status', event.target.value)}>
          <option value="">{lang === 'zh' ? '全部状态' : 'All statuses'}</option>
          <option value="published">{t('publishedOption')}</option>
          <option value="draft">{t('draftOption')}</option>
        </select>
        <button className="collection-quiet" type="button" onClick={() => navigate('/trash?tab=post')}>
          <IconTrash2 size={16} /> {t('deletedItems')}
        </button>
      </div>
      <SlotRenderer target="post_list.action_bar" />
      {isLoading ? <PostsSkeleton /> : posts.length === 0 ? (
        search || status || categoryId ? <p className="collection-empty" role="status">{lang === 'zh' ? '没有匹配的内容' : 'No matching content'}</p> : <PostEmptyState t={t} />
      ) : (
        <>
          <CollectionBar count={selectionCount} total={posts.length} busy={batchDeleteMutation.isPending || publish.isPending}
            publish={draftIds.length ? { pending: publish.isPending, label: publishLabel, onClick: () => setConfirmPublish(true) } : undefined}
            onToggleAll={toggleSelectAll} onClear={() => setSelectedIds(new Set())} onDelete={() => setBatchDeleteTarget(true)} />
          <ul className="collection-rows">
            {posts.map(post => {
              const path = `/${post.content_type === 'page' ? 'pages' : 'posts'}/${post.slug}`;
              const date = post.published_at || post.created_at;
              const edit = () => navigate(`/posts/${post.id}/edit`);
              return (
                <li className="collection-row" key={post.id} data-selected={selectedIds.has(post.id)}>
                  <label className="collection-check collection-row-check">
                    <input type="checkbox" aria-label={post.title} disabled={publish.isPending} checked={selectedIds.has(post.id)} onChange={() => toggleSelect(post.id)} />
                  </label>
                  <div className="collection-row-copy">
                    <h2><button type="button" className="collection-title" onClick={edit}>{post.title}</button></h2>
                    <div className="collection-meta">
                      <code>{path}</code><span>{categories.find(item => item.id === post.category_id)?.name || t('uncategorized')}</span>
                      {post.tags?.map(tag => <span key={tag.id}>#{tag.name}</span>)}
                      <time dateTime={date}>{formatDate(date)}</time>
                    </div>
                    {post.excerpt && <p className="collection-description">{post.excerpt}</p>}
                  </div>
                  <div className="collection-row-actions">
                    <StatusBadge status={post.status} />
                    <button className="collection-quiet" type="button" onClick={edit}>{t('editPost')}</button>
                    <a className="collection-icon" aria-label={t('viewOnHomepage')}
                      href={buildPublicUrl(siteUrl, post.slug, post.content_type)} target="_blank" rel="noopener noreferrer"><IconEye /></a>
                    <button disabled={publish.isPending} className="collection-icon collection-danger" type="button" aria-label={t('deletePost')}
                      onClick={() => setDeleteTarget({ id: post.id, title: post.title })}><IconTrash2 /></button>
                  </div>
                </li>
              );
            })}
          </ul>
          <div className="collection-pagination">
            <span>{format('paginationInfo', { start: (page - 1) * 10 + 1, end: Math.min(page * 10, total), total })}</span>
            <Pagination page={page} pages={pages} onPageChange={changePage} />
          </div>
        </>
      )}

      <ConfirmDialog open={confirmPublish && draftIds.length > 0} variant="info"
        title={publishLabel} confirmText={lang === 'zh' ? '确认发布' : 'Publish'}
        message={lang === 'zh'
          ? `立即发布选中的 ${draftIds.length} 篇草稿？其他状态的内容将保持不变。`
          : `Publish ${draftIds.length} selected drafts now? Other statuses will be left unchanged.`}
        onClose={() => setConfirmPublish(false)} onConfirm={() => publish.mutate(draftIds)} />

      {/* 单个删除确认 */}
      <ConfirmDialog
        open={!!deleteTarget}
        onClose={() => setDeleteTarget(null)}
        onConfirm={() => deleteTarget && deleteMutation.mutate(deleteTarget.id)}
        title={t('deletePostTitle')}
        message={format('deletePostMessage', { title: deleteTarget?.title || '' })}
        confirmText={t('deleteConfirm')} variant="danger"
      />

      {/* 批量删除确认 */}
      <ConfirmDialog
        open={batchDeleteTarget && selectionCount > 0}
        onClose={() => setBatchDeleteTarget(false)}
        onConfirm={() => batchDeleteMutation.mutate(visibleSelection)}
        title={t('batchDeletePostsTitle')}
        message={format('batchDeletePostsMessage', { count: selectionCount })}
        confirmText={format('deleteCountPostsConfirm', { count: selectionCount })} variant="danger"
      />

    </>
  );
}
