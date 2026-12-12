import { usePostCounts } from '../hooks/usePostCounts';
import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useQuery, useMutation } from '@tanstack/react-query';
import { apiData, API_PREFIX, getQueryClient } from '../lib/api';
import type { Category } from '../types';
import { PageHeader } from '../components/PageHeader';
import { CollectionBar } from '../components/CollectionBar';
import { Button } from '../components/Button';
import { Modal } from '../components/Modal';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { Input } from '../components/Input';
import { Textarea } from '../components/Textarea';
import { EmptyState } from '../components/EmptyState';
import { CardTableSkeleton } from '../components/Skeleton';
import { IconFolderOpen, IconPlus, IconPencil, IconTrash2, IconSearch } from '../components/Icons';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';

export default function Categories() {
  const { data: counts } = usePostCounts('category');
  const toast = useToast();
  const { t, format, lang } = useI18n();
  const [editorOpen, setEditorOpen] = useState(false);
  const [editing, setEditing] = useState<Category | null>(null);
  const [name, setName] = useState('');
  const [slug, setSlug] = useState('');
  const [desc, setDesc] = useState('');
  const [deleteTarget, setDeleteTarget] = useState<{ id: string; name: string } | null>(null);
  const navigate = useNavigate();
  const [filter, setFilter] = useState('');

  // 批量选择
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [batchDeleteOpen, setBatchDeleteOpen] = useState(false);

  const { data: items = [], isLoading } = useQuery({
    queryKey: ['categories'],
    queryFn: () => apiData<Category[]>(`${API_PREFIX}/categories`),
  });

  const saveMutation = useMutation({
    mutationFn: async ({ isEdit, catId, body }: {
      isEdit: boolean;
      catId?: string;
      body: { name: string; slug?: string; description: string | null };
    }) => {
      if (isEdit) {
        return apiData(`${API_PREFIX}/admin/categories/${catId}`, { method: 'PATCH', body: JSON.stringify(body) });
      }
      return apiData(`${API_PREFIX}/admin/categories`, { method: 'POST', body: JSON.stringify(body) });
    },
    onSuccess: () => {
      toast(t('saveSuccess'), 'success');
      closeEditor();
      getQueryClient().invalidateQueries({ queryKey: ['categories'] });
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('saveFailed'), 'error');
    },
  });

  const deleteMutation = useMutation({
    mutationFn: (catId: string) =>
      apiData(`${API_PREFIX}/admin/categories/${catId}`, { method: 'DELETE' }),
    onSuccess: (_, catId) => {
      toast(t('deleteSuccess'), 'success');
      setSelectedIds(prev => { const next = new Set(prev); next.delete(catId); return next; });
      setDeleteTarget(null);
      getQueryClient().invalidateQueries({ queryKey: ['categories'] });
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('deleteFailed'), 'error');
      setDeleteTarget(null);
    },
  });

  const batchDeleteMutation = useMutation({
    mutationFn: async (ids: string[]) => {
      await Promise.all(ids.map(id =>
        apiData(`${API_PREFIX}/admin/categories/${id}`, { method: 'DELETE' })
      ));
    },
    onSuccess: (_, ids) => {
      toast(format('batchDeleteCategoriesSuccess', { count: ids.length }), 'success');
      setSelectedIds(new Set());
      setBatchDeleteOpen(false);
      getQueryClient().invalidateQueries({ queryKey: ['categories'] });
    },
    onError: (error) => {
      void getQueryClient().invalidateQueries({ queryKey: ['categories'] });
      toast(error instanceof Error ? error.message : t('batchDeleteFailed'), 'error');
      setBatchDeleteOpen(false);
    },
  });

  function openEditor(item?: Category) {
    setEditing(item || null); setName(item?.name || ''); setSlug(item?.slug || '');
    setDesc(item?.description || ''); setEditorOpen(true);
  }

  function closeEditor() {
    setEditorOpen(false); setEditing(null); setName(''); setSlug(''); setDesc('');
  }

  function handleSave() {
    if (!name.trim()) { toast(t('categoryNameRequired'), 'error'); return; }
    const body = { name: name.trim(), slug: slug || undefined, description: desc || null };
    saveMutation.mutate({
      isEdit: !!editing?.id,
      catId: editing?.id,
      body,
    });
  }

  function confirmDelete() {
    if (!deleteTarget) return;
    deleteMutation.mutate(deleteTarget.id);
  }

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
  const searchLabel = lang === 'zh' ? '搜索分类' : 'Search categories';

  function toggleSelectAll() {
    setSelectedIds(selection.length === matching.length ? new Set() : new Set(matching.map(item => item.id)));
  }

  return (
    <>
      <PageHeader
        title={t('categoriesTitle')}
        subtitle={format('categoriesCount', { count: items.length })}
        actions={<Button onClick={() => openEditor()}><IconPlus size={16} /> {t('newCategory')}</Button>}
      />
      <div className="collection-filters">
        <label className="collection-search">
          <IconSearch aria-hidden="true" />
          <input type="search" aria-label={searchLabel} placeholder={searchLabel} value={filter}
            onChange={event => { setFilter(event.target.value); setSelectedIds(new Set()); }} />
        </label>
        <button type="button" className="collection-quiet" onClick={() => navigate('/trash?tab=category')}>
          <IconTrash2 size={16} /> {t('deletedItems')}
        </button>
      </div>
      <CollectionBar count={selection.length} total={matching.length} busy={batchDeleteMutation.isPending}
        onToggleAll={toggleSelectAll} onClear={() => setSelectedIds(new Set())} onDelete={() => setBatchDeleteOpen(true)} />
      {isLoading ? <CardTableSkeleton cols={3} rows={4} /> : matching.length > 0 ? (
        <ul className="collection-rows">
          {matching.map(item => (
            <li key={item.id} className="collection-row" data-selected={selectedIds.has(item.id)}>
              <label className="collection-check collection-row-check">
                <input type="checkbox" aria-label={item.name} checked={selectedIds.has(item.id)}
                  onChange={() => toggleSelect(item.id)} />
              </label>
              <div className="collection-row-copy">
                <h2>{item.name}</h2>
                <span className="taxonomy-total">{counts ? format('postsCount', { count: counts[item.id] ?? 0 }) : '—'}</span>
                <code>/categories/{item.slug}</code>
                {item.description && <p className="collection-description">{item.description}</p>}
              </div>
              <div className="collection-row-actions">
                <button type="button" className="collection-icon" aria-label={t('editCategory')}
                  onClick={() => openEditor(item)}><IconPencil /></button>
                <button type="button" className="collection-icon collection-danger" aria-label={t('deleteCategory')}
                  onClick={() => setDeleteTarget({ id: item.id, name: item.name })}><IconTrash2 /></button>
              </div>
            </li>
          ))}
        </ul>
      ) : (
        <EmptyState icon={<IconFolderOpen size={28} />}
          message={filter.trim() ? (lang === 'zh' ? '没有匹配的结果' : 'No matching results') : t('noCategories')} />
      )}
      <ConfirmDialog open={!!deleteTarget} onClose={() => setDeleteTarget(null)} onConfirm={confirmDelete}
        title={t('deleteCategoryTitle')} message={format('deleteCategoryMessage', { name: deleteTarget?.name || '' })} variant="danger" confirmText={t('delete')} />

      <ConfirmDialog open={batchDeleteOpen} onClose={() => setBatchDeleteOpen(false)} onConfirm={() => batchDeleteMutation.mutate(selection)}
        title={t('batchDeleteCategoryTitle')} message={format('batchDeleteCategoryMessage', { count: selection.length })}
        variant="danger" confirmText={format('deleteCountConfirm', { count: selection.length })} />

      <Modal open={editorOpen} onClose={closeEditor} title={editing ? t('editCategoryTitle') : t('createCategoryTitle')}
        actions={<><Button variant="ghost" onClick={closeEditor}>{t('cancel')}</Button><Button onClick={handleSave} disabled={saveMutation.isPending} loading={saveMutation.isPending}>{t('save')}</Button></>}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: '18px' }}>
          <Input label={t('categoryName')} id="taxonomy-name" value={name} onChange={(e) => setName(e.target.value)} placeholder={t('categoryNamePlaceholder')} />
          <Input label={t('slugLabel')} id="taxonomy-slug" value={slug} onChange={(e) => setSlug(e.target.value)} placeholder={t('categorySlugPlaceholder')} />
          <Textarea label={t('descriptionLabel')} id="taxonomy-description" value={desc} onChange={(e) => setDesc(e.target.value)} placeholder={t('categoryDescPlaceholder')} minRows={3} />
        </div>
      </Modal>
    </>
  );
}
