import { usePostCounts } from '../hooks/usePostCounts';
import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useQuery, useMutation } from '@tanstack/react-query';
import { apiData, API_PREFIX, getQueryClient } from '../lib/api';
import type { Tag } from '../types';
import { PageHeader } from '../components/PageHeader';
import { CollectionBar } from '../components/CollectionBar';
import { Button } from '../components/Button';
import { Modal } from '../components/Modal';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { Input } from '../components/Input';
import { EmptyState } from '../components/EmptyState';
import { Skeleton } from '../components/Skeleton';
import { IconTag, IconPlus, IconPencil, IconTrash2, IconSearch } from '../components/Icons';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';

export default function Tags() {
  const { data: counts } = usePostCounts('tag');
  const toast = useToast();
  const { t, format, lang } = useI18n();
  const navigate = useNavigate();
  const [filter, setFilter] = useState('');

  const { data: items = [], isLoading } = useQuery({
    queryKey: ['tags'],
    queryFn: () => apiData<Tag[]>(`${API_PREFIX}/tags`),
  });

  // Modal 状态：新建或编辑
  const [editorOpen, setEditorOpen] = useState(false);
  const [editingTag, setEditingTag] = useState<Tag | null>(null);
  const [name, setName] = useState('');
  const [slug, setSlug] = useState('');

  // 删除状态
  const [deleteTag, setDeleteTag] = useState<Tag | null>(null);

  // 批量选择状态
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [batchDeleteOpen, setBatchDeleteOpen] = useState(false);

  const saveMutation = useMutation({
    mutationFn: async ({ isEdit, tagId, body }: {
      isEdit: boolean;
      tagId?: string;
      body: { name: string; slug?: string };
    }) => {
      if (isEdit) {
        return apiData(`${API_PREFIX}/admin/tags/${tagId}`, {
          method: 'PATCH',
          body: JSON.stringify(body),
        });
      }
      return apiData(`${API_PREFIX}/admin/tags`, {
        method: 'POST',
        body: JSON.stringify(body),
      });
    },
    onSuccess: () => {
      getQueryClient().invalidateQueries({ queryKey: ['tags'] });
      closeEditor();
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('saveFailed'), 'error');
    },
  });

  const deleteMutation = useMutation({
    mutationFn: (tagId: string) =>
      apiData(`${API_PREFIX}/admin/tags/${tagId}`, { method: 'DELETE' }),
    onSuccess: (_, tagId) => {
      toast(t('deleteSuccess'), 'success');
      setSelectedIds(prev => { const next = new Set(prev); next.delete(tagId); return next; });
      setDeleteTag(null);
      getQueryClient().invalidateQueries({ queryKey: ['tags'] });
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('deleteFailed'), 'error');
      setDeleteTag(null);
    },
  });

  const batchDeleteMutation = useMutation({
    mutationFn: async (ids: string[]) => {
      await Promise.all(ids.map(id =>
        apiData(`${API_PREFIX}/admin/tags/${id}`, { method: 'DELETE' })
      ));
    },
    onSuccess: (_, ids) => {
      toast(format('tagsDeletedSuccess', { count: ids.length }), 'success');
      setSelectedIds(new Set());
      setBatchDeleteOpen(false);
      getQueryClient().invalidateQueries({ queryKey: ['tags'] });
    },
    onError: (error) => {
      void getQueryClient().invalidateQueries({ queryKey: ['tags'] });
      toast(error instanceof Error ? error.message : t('batchDeleteFailed'), 'error');
      setBatchDeleteOpen(false);
    },
  });

  // 打开新建
  function openCreate() {
    setEditingTag(null);
    setName('');
    setSlug('');
    setEditorOpen(true);
  }

  // 打开编辑
  function openEdit(tag: Tag) {
    setEditingTag(tag);
    setName(tag.name);
    setSlug(tag.slug || '');
    setEditorOpen(true);
  }

  function closeEditor() {
    setEditorOpen(false);
    setEditingTag(null);
    setName('');
    setSlug('');
  }

  async function handleSave() {
    if (!name.trim()) { toast(t('tagNameRequired'), 'error'); return; }
    saveMutation.mutate({
      isEdit: !!editingTag,
      tagId: editingTag?.id,
      body: { name: name.trim(), slug: slug || undefined },
    });
  }

  function confirmDelete() {
    if (!deleteTag) return;
    deleteMutation.mutate(deleteTag.id);
  }

  // 选择逻辑
  function toggleSelect(id: string) {
    setSelectedIds(prev => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  const matching = items.filter(item => `${item.name} ${item.slug}`.toLocaleLowerCase().includes(filter.trim().toLocaleLowerCase()));
  const selection = matching.filter(item => selectedIds.has(item.id)).map(item => item.id);
  const searchLabel = lang === 'zh' ? '搜索标签' : 'Search tags';

  function toggleSelectAll() {
    setSelectedIds(selection.length === matching.length ? new Set() : new Set(matching.map(item => item.id)));
  }

  return (
    <>
      <PageHeader
        title={t('tagsTitle')}
        subtitle={format('tagsCount', { count: items.length })}
        actions={<Button onClick={openCreate}><IconPlus size={16} /> {t('newTag')}</Button>}
      />
      <div className="collection-filters">
        <label className="collection-search">
          <IconSearch aria-hidden="true" />
          <input type="search" aria-label={searchLabel} placeholder={searchLabel} value={filter}
            onChange={event => { setFilter(event.target.value); setSelectedIds(new Set()); }} />
        </label>
        <button type="button" className="collection-quiet" onClick={() => navigate('/trash?tab=tag')}>
          <IconTrash2 size={16} /> {t('deletedItems')}
        </button>
      </div>
      <CollectionBar count={selection.length} total={matching.length} busy={batchDeleteMutation.isPending}
        onToggleAll={toggleSelectAll} onClear={() => setSelectedIds(new Set())} onDelete={() => setBatchDeleteOpen(true)} />
      {isLoading ? <Skeleton width="100%" height={108} /> : matching.length > 0 ? (
        <ul className="collection-tag-stage">
          {matching.map(item => (
            <li key={item.id} className="collection-tag" data-selected={selectedIds.has(item.id)}>
              <label className="collection-check collection-row-check">
                <input type="checkbox" aria-label={item.name} checked={selectedIds.has(item.id)}
                  onChange={() => toggleSelect(item.id)} />
              </label>
              <div className="collection-row-copy">
                <h2>#{item.name}</h2>
                <span className="taxonomy-total">{counts ? format('postsCount', { count: counts[item.id] ?? 0 }) : '—'}</span>
                <code>{item.slug}</code>
              </div>
              <div className="collection-row-actions">
                <button type="button" className="collection-icon" aria-label={t('editTag')}
                  onClick={() => openEdit(item)}><IconPencil /></button>
                <button type="button" className="collection-icon collection-danger" aria-label={t('deleteTag')}
                  onClick={() => setDeleteTag(item)}><IconTrash2 /></button>
              </div>
            </li>
          ))}
        </ul>
      ) : (
        <EmptyState icon={<IconTag size={28} />}
          message={filter.trim() ? (lang === 'zh' ? '没有匹配的结果' : 'No matching results') : t('noTags')} />
      )}
      <ConfirmDialog
        open={!!deleteTag}
        onClose={() => setDeleteTag(null)}
        onConfirm={confirmDelete}
        title={t('deleteTagTitle')}
        message={format('deleteTagMessage', { name: deleteTag?.name || '' })}
        variant="danger"
        confirmText={t('delete')}
      />

      {/* 批量删除确认 */}
      <ConfirmDialog
        open={batchDeleteOpen}
        onClose={() => setBatchDeleteOpen(false)}
        onConfirm={() => batchDeleteMutation.mutate(selection)}
        title={t('batchDeleteTagTitle')}
        message={format('batchDeleteTagMessage', { count: selection.length })}
        variant="danger"
        confirmText={format('deleteCountConfirm', { count: selection.length })}
      />

      {/* 新建/编辑 Modal */}
      <Modal
        open={editorOpen}
        onClose={closeEditor}
        title={editingTag ? t('editTagTitle') : t('createTagTitle')}
        width="420px"
        actions={
          <>
            <Button variant="ghost" onClick={closeEditor}>{t('cancel')}</Button>
            <Button onClick={handleSave} disabled={saveMutation.isPending} loading={saveMutation.isPending}>{t('save')}</Button>
          </>
        }
      >
        <div style={{ display: 'flex', flexDirection: 'column', gap: '18px' }}>
          <Input
            label={lang === 'zh' ? '标签名称' : 'Tag name'} id="taxonomy-name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={t('tagNamePlaceholder')}
            autoFocus
          />
          <Input
            label={t('slugLabel')} id="taxonomy-slug"
            value={slug}
            onChange={(e) => setSlug(e.target.value)}
            placeholder={t('tagSlugPlaceholder')}
          />
        </div>
      </Modal>
    </>
  );
}
