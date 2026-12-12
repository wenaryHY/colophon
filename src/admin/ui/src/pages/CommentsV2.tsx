import { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { useQuery, useMutation } from '@tanstack/react-query';
import { apiData, paginationPages, getQueryClient } from '../lib/api';
import type { Comment, PaginatedResponse } from '../types';
import { PageHeader } from '../components/PageHeader';
import { Button } from '../components/Button';
import { StatusBadge } from '../components/StatusBadge';
import { Pagination } from '../components/Pagination';
import { EmptyState } from '../components/EmptyState';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { PostsSkeleton } from '../components/Skeleton';
import { IconMessageSquare, IconTrash2, IconExternalLink } from '../components/Icons';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';
import './comments.css';

type Filter = '' | 'pending' | 'approved' | 'rejected';
type Action = 'approve' | 'reject' | 'delete';
type Job = { action: Action; ids: string[] };

function list(status: Filter, page: number, size: number) {
  const params = new URLSearchParams({ page: String(page), page_size: String(size) });
  if (status) params.set('status', status);
  return apiData<PaginatedResponse<Comment>>('/admin/comments?' + params);
}

function refreshComments() {
  const client = getQueryClient();
  return Promise.all(['comments', 'dashboard-comments'].map(key => client.invalidateQueries({ queryKey: [key] })));
}

export default function CommentsV2() {
  const toast = useToast();
  const { t, format, lang } = useI18n();
  const zh = lang === 'zh';
  const [page, setPage] = useState(1);
  const [filter, setFilter] = useState<Filter>('');
  const [selected, setSelected] = useState<string[]>([]);
  const [confirm, setConfirm] = useState<Job | null>(null);
  const { data, isLoading, isError, refetch } = useQuery({
    queryKey: ['comments', { page, filter }],
    queryFn: () => list(filter, page, 15),
    staleTime: 0,
  });
  const { data: pending } = useQuery({
    queryKey: ['comments', 'pending-total'],
    queryFn: async () => (await list('pending', 1, 1)).pagination.total,
    staleTime: 0,
  });
  useEffect(() => {
    const handler = () => void refreshComments();
    window.addEventListener('colophon:ws_reconnected', handler);
    return () => window.removeEventListener('colophon:ws_reconnected', handler);
  }, []);

  const items = data?.items ?? [];
  const pages = data ? paginationPages(data) : 1;
  const checked = items.filter(item => selected.includes(item.id));
  const waiting = checked.filter(item => item.status === 'pending').map(item => item.id);
  const error = (err: Error) => toast(err.message || t('actionFailed'), 'error');

  // Freeze the review set before confirmation so new arrivals are never approved implicitly.
  const prepareAll = useMutation({
    mutationFn: async () => {
      const first = await list('pending', 1, 100);
      const ids = new Set(first.items.map(c => c.id));
      for (let index = 2; index <= paginationPages(first); index++) {
        const next = await list('pending', index, 100);
        next.items.forEach(c => ids.add(c.id));
      }
      return [...ids];
    },
    onSuccess: ids => {
      if (ids.length) setConfirm({ action: 'approve', ids });
      else void refreshComments();
    },
    onError: error,
  });

  const moderate = useMutation({
    mutationFn: async ({ action, ids }: Job) => {
      const failed: string[] = [];
      for (const id of ids) {
        try {
          const path = '/admin/comments/' + id;
          if (action === 'delete') await apiData(path, { method: 'DELETE' });
          else await apiData(path + '/' + action, { method: 'POST' });
        } catch { failed.push(id); }
      }
      return failed;
    },
    onSuccess: async (failed, { action, ids }) => {
      const done = ids.length - failed.length;
      if (failed.length) toast(zh ? `已处理 ${done} 条，${failed.length} 条失败` : `${done} updated, ${failed.length} failed`, 'error');
      else toast(t(action === 'approve' ? 'approvedSuccess' : action === 'reject' ? 'rejectedSuccess' : 'movedToTrashSuccess'), 'success');
      setSelected(current => current.filter(id => !ids.includes(id) || failed.includes(id)));
      if ((filter || action === 'delete') && page > 1 && done >= items.length) setPage(page - 1);
      await refreshComments();
    },
  });
  const busy = moderate.isPending || prepareAll.isPending;
  const tabs = [['', zh ? '全部' : 'All'], ['pending', t('statusPending')], ['approved', t('statusApproved')], ['rejected', t('statusRejected')]] as const;
  const approving = confirm?.action === 'approve';
  const count = confirm?.ids.length ?? 0;
  const changePage = (next: number) => { setSelected([]); setPage(next); };

  return (
    <>
      <PageHeader title={t('commentsTitle')} subtitle={data && format('commentsCount', { count: data.pagination.total })} />
      <div className="collection-filters comment-filters">
        <div className="collection-segments">
          {tabs.map(([key, title]) => (
            <button key={key} disabled={busy} aria-pressed={key === filter} onClick={() => { setFilter(key); changePage(1); }}>
              {title}{key === 'pending' && pending != null && ` (${pending})`}
            </button>
          ))}
        </div>
        {!!pending && <Button disabled={busy} loading={prepareAll.isPending} onClick={() => prepareAll.mutate()}>
          {zh ? '全部通过' : 'Approve all'}
        </Button>}
        <Link className="collection-quiet" to="/trash?tab=comment"><IconTrash2 size={16} />{t('deletedItems')}</Link>
      </div>
      {isLoading ? <PostsSkeleton /> : isError ? (
        <Button onClick={() => void refetch()}>{zh ? '重新加载评论' : 'Retry'}</Button>
      ) : !items.length ? <EmptyState icon={<IconMessageSquare />} message={t('noComments')} /> : (
        <>
          <div className="collection-selection" data-selected={!!checked.length}>
            <label className="collection-check">
              <input type="checkbox" disabled={busy} checked={checked.length === items.length}
                ref={el => { if (el) el.indeterminate = !!checked.length && checked.length < items.length; }}
                onChange={e => setSelected(e.target.checked ? items.map(c => c.id) : [])} />
              {t('selectAll')}
            </label>
            {!!checked.length && <>
              <span role="status">{format('selectedCount', { count: checked.length })}</span>
              <div className="collection-selection-actions">
                <Button variant="ghost" size="sm" disabled={busy} onClick={() => setSelected([])}>{t('cancel')}</Button>
                {!!waiting.length && <>
                  <Button size="sm" disabled={busy} onClick={() => moderate.mutate({ action: 'approve', ids: waiting })}>{t('batchApprove')}</Button>
                  <Button size="sm" variant="warning" disabled={busy} onClick={() => moderate.mutate({ action: 'reject', ids: waiting })}>{t('batchReject')}</Button>
                </>}
                <Button size="sm" variant="danger" disabled={busy} onClick={() => setConfirm({ action: 'delete', ids: checked.map(c => c.id) })}>{t('batchDelete')}</Button>
              </div>
            </>}
          </div>
          <ul className="collection-rows">
            {items.map(c => (
              <li key={c.id} className="collection-row comment-row" data-selected={selected.includes(c.id)}>
                <label className="collection-check collection-row-check">
                  <input type="checkbox" aria-label={c.content} checked={selected.includes(c.id)} disabled={busy}
                    onChange={e => setSelected(e.target.checked ? [...selected, c.id] : selected.filter(id => id !== c.id))} />
                </label>
                <div className="collection-row-copy">
                  <div className="comment-author">
                    <strong>{c.display_name}</strong><code>@{c.username}</code>
                    <StatusBadge status={c.status} /><time dateTime={c.created_at}>{c.created_at.slice(0, 16).replace('T', ' ')}</time>
                  </div>
                  <p>{c.content}</p>
                  {c.post_title ? <a href={`/${c.post_content_type === 'page' ? 'pages' : 'posts'}/${c.post_slug}`} target="_blank" rel="noreferrer">
                    {c.post_title} <IconExternalLink size={12} />
                  </a> : <del>{t('deletedPost')}</del>}
                </div>
                <div className="collection-row-actions">
                  {c.status !== 'approved' && <button className="collection-quiet comment-approve" disabled={busy}
                    onClick={() => moderate.mutate({ action: 'approve', ids: [c.id] })}>{t('approveAction')}</button>}
                  {c.status !== 'rejected' && <button className="collection-quiet comment-reject" disabled={busy}
                    onClick={() => moderate.mutate({ action: 'reject', ids: [c.id] })}>{t('rejectAction')}</button>}
                  <button className="collection-icon collection-danger" disabled={busy} aria-label={t('moveToTrash')}
                    onClick={() => setConfirm({ action: 'delete', ids: [c.id] })}><IconTrash2 /></button>
                </div>
              </li>
            ))}
          </ul>
          <Pagination page={page} pages={pages} onPageChange={changePage} />
        </>
      )}
      <ConfirmDialog open={!!confirm} onClose={() => setConfirm(null)} onConfirm={() => confirm && moderate.mutate(confirm)}
        title={approving ? t('batchApprove') : t('deleteCommentTitle')}
        message={approving ? (zh ? `通过全部 ${count} 条待审核评论？包括其他分页的评论。` : `Approve all ${count} pending comments across all pages?`)
          : format('batchDeleteCommentMessage', { count })}
        variant={approving ? 'info' : 'danger'} confirmText={approving ? t('approveAction') : t('moveToTrashConfirm')} />
    </>
  );
}
