import { useMemo, useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { PageHeader } from '../components/PageHeader';
import './media-categories.css';
import { Button } from '../components/Button';
import { Input } from '../components/Input';
import { Textarea } from '../components/Textarea';
import { Modal } from '../components/Modal';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { EmptyState } from '../components/EmptyState';
import { CardTableSkeleton } from '../components/Skeleton';
import { useToast } from '../contexts/ToastContext';
import { useMediaCategories } from '../hooks/useMediaCategories';
import { useI18n } from '../i18n';
import type { CreateMediaCategoryRequest, MediaCategory, UpdateMediaCategoryRequest } from '../types';
import { IconSearch, IconFolder, IconPlus, IconEdit2, IconTrash2, IconImage, IconFileText, IconArchive, IconFolderOpen } from '../components/Icons';

const defaults = ['cat_image', 'cat_audio', 'cat_video', 'cat_document', 'cat_archive', 'cat_other'];

const INITIAL_FORM = {
  name: '',
  slug: '',
  description: '',
  icon: '',
  color: '#ff6b35',
  sort_order: '0',
};

const getPredefinedIcons = (t: (key: string) => string) => [
  { id: 'folder', name: t('folderIcon'), icon: <IconFolder size={18} /> },
  { id: 'folder-open', name: t('folderOpenIcon'), icon: <IconFolderOpen size={18} /> },
  { id: 'image', name: t('imageIcon'), icon: <IconImage size={18} /> },
  { id: 'file', name: t('fileIcon'), icon: <IconFileText size={18} /> },
  { id: 'archive', name: t('archiveIcon'), icon: <IconArchive size={18} /> },
];

export default function MediaCategories() {
  const { t, format, lang } = useI18n();
  const toast = useToast();
  const navigate = useNavigate();
  const { categories, loading, error, fetch, create, update, remove } = useMediaCategories();
  const PREDEFINED_ICONS = useMemo(() => getPredefinedIcons(t), [t]);
  const [editorOpen, setEditorOpen] = useState(false);
  const [editing, setEditing] = useState<MediaCategory | null>(null);
  const [saving, setSaving] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<MediaCategory | null>(null);
  const [form, setForm] = useState(INITIAL_FORM);

  const sortedCategories = useMemo(
    () => [...categories].sort((a, b) => a.sort_order - b.sort_order || a.name.localeCompare(b.name)),
    [categories],
  );

  const zh = lang === 'zh';
  const other = categories.find(c => c.id === 'cat_other')?.name ?? (zh ? '其他' : 'Other');
  const [query, setQuery] = useState('');
  const searchLabel = zh ? '搜索媒体分类' : 'Search media categories';
  const visible = sortedCategories.filter(item =>
    [item.name, item.slug, item.description].some(field => field?.toLowerCase().includes(query.trim().toLowerCase())));

  function updateForm<K extends keyof typeof INITIAL_FORM>(key: K, value: (typeof INITIAL_FORM)[K]) {
    setForm((prev) => ({ ...prev, [key]: value }));
  }

  function resetEditor() {
    setEditorOpen(false);
    setEditing(null);
    setSaving(false);
    setForm(INITIAL_FORM);
  }

  function openCreate() {
    setEditing(null);
    setForm(INITIAL_FORM);
    setEditorOpen(true);
  }

  function openEdit(item: MediaCategory) {
    setEditing(item);
    setForm({
      name: item.name,
      slug: item.slug,
      description: item.description || '',
      icon: item.icon || '',
      color: item.color || '#ff6b35',
      sort_order: String(item.sort_order ?? 0),
    });
    setEditorOpen(true);
  }

  async function handleSave() {
    if (!form.name.trim()) {
      toast(t('mediaCategoryNameRequired'), 'error');
      return;
    }

    const sortOrder = Number(form.sort_order || '0');
    if (!Number.isSafeInteger(sortOrder)) {
      toast(t('sortOrderInvalid'), 'error');
      return;
    }

    const payload: CreateMediaCategoryRequest | UpdateMediaCategoryRequest = {
      name: form.name.trim(),
      slug: form.slug.trim() || undefined,
      description: form.description.trim() || (editing ? '' : undefined),
      icon: form.icon.trim() || undefined,
      color: form.color.trim() || undefined,
      sort_order: sortOrder,
    };

    setSaving(true);
    try {
      if (editing) {
        await update(editing.id, payload);
        toast(t('mediaCategoryUpdated'), 'success');
      } else {
        await create(payload as CreateMediaCategoryRequest);
        toast(t('mediaCategoryCreated'), 'success');
      }
      resetEditor();
    } catch (error) {
      toast(error instanceof Error ? error.message : t('saveMediaCategoryFailed'), 'error');
    } finally {
      setSaving(false);
    }
  }

  async function handleDelete() {
    if (!deleteTarget) return;
    try {
      await remove(deleteTarget.id);
      toast(t('mediaCategoryDeleted'), 'success');
    } catch (error) {
      toast(error instanceof Error ? error.message : t('deleteMediaCategoryFailed'), 'error');
    } finally {
      setDeleteTarget(null);
    }
  }

  if (loading && categories.length === 0) {
    return <CardTableSkeleton cols={5} rows={4} />;
  }

  return (
    <>
      <PageHeader
        title={t('mediaCategoriesTitle')}
        subtitle={format('mediaCategoriesSubtitle', { count: categories.length })}
        actions={
          <Button onClick={openCreate}>
            <IconPlus size={14} /> {t('newMediaCategory')}
          </Button>
        }
      />
      <div className="collection-filters">
        <label className="collection-search">
          <IconSearch />
          <input type="search" aria-label={searchLabel} placeholder={searchLabel} value={query}
            onChange={e => setQuery(e.target.value)} />
        </label>
        <button className="collection-quiet" onClick={() => void fetch()}>{t('refreshList')}</button>
        <button className="collection-quiet" onClick={() => navigate('/trash?tab=media_category')}>
          <IconTrash2 size={16} />{t('deletedItems')}
        </button>
        <Link className="collection-quiet" to="/upload">{t('upload')}</Link>
      </div>
      {error ? <p role="alert">{t('loadMediaCategoriesFailed')}</p> : !visible.length ? (
        <EmptyState icon={<IconFolder size={28} />} message={query ? (zh ? '没有匹配的分类' : 'No matches') : t('noMediaCategories')} />
      ) : (
        <ul className="collection-rows">
          {visible.map(item => {
            const builtIn = defaults.includes(item.id);
            const icon = PREDEFINED_ICONS.find(i => i.id === item.icon);
            const link = '/upload?category=' + encodeURIComponent(item.slug);
            return (
              <li key={item.id} className="collection-row media-category-row">
                <span className="category-mark" title={icon?.name || t('defaultIcon')} style={{ color: item.color || undefined }}>
                  {icon?.icon ?? (item.icon || <IconFolder />)}
                </span>
                <div className="collection-row-copy">
                  <h2><Link to={link}>{item.name}</Link></h2>
                  <div className="collection-meta"><code>{item.slug}</code><span>{t('mediaCategorySort')} {item.sort_order}</span></div>
                  {item.description && <p className="collection-description">{item.description}</p>}
                </div>
                <div className="collection-row-actions">
                  <Link className="collection-quiet category-count" to={link}>{item.media_count} {zh ? '项资源' : 'assets'}</Link>
                  <button className="collection-icon" title={t('editMediaCategory')} onClick={() => openEdit(item)}><IconEdit2 /></button>
                  {builtIn ? <span className="category-built-in">{zh ? '内置' : 'Built-in'}</span> :
                    <button className="collection-icon collection-danger" title={t('deleteMediaCategory')}
                      onClick={() => setDeleteTarget(item)}><IconTrash2 /></button>}
                </div>
              </li>
            );
          })}
        </ul>
      )}

      <Modal
        open={editorOpen}
        onClose={resetEditor}
        title={editing ? t('editMediaCategoryTitle') : t('createMediaCategoryTitle')}
        actions={(
          <>
            <Button variant="ghost" onClick={resetEditor}>{t('cancel')}</Button>
            <Button onClick={handleSave} disabled={saving} loading={saving}>{t('save')}</Button>
          </>
        )}
      >
        <div className="category-form">
          <div className="category-sample">
            <span className="category-mark" style={{ color: form.color }}>
              {PREDEFINED_ICONS.find(i => i.id === form.icon)?.icon ?? (form.icon || <IconFolder />)}
            </span>
            <div><strong>{form.name || t('previewLabel')}</strong><code>{form.slug}</code></div>
          </div>
          <Input id="category-name" label={t('mediaCategoryName')} value={form.name} onChange={e => updateForm('name', e.target.value)} placeholder={t('mediaCategoryNamePlaceholder')} />
          <Input id="category-slug" label={t('mediaCategorySlug')}
            value={form.slug} onChange={e => updateForm('slug', e.target.value)} placeholder={t('mediaCategorySlugPlaceholder')} />
          <Textarea id="category-description" label={t('mediaCategoryDesc')} value={form.description} onChange={e => updateForm('description', e.target.value)} placeholder={t('mediaCategoryDescPlaceholder')} minRows={2} />
          <fieldset>
            <legend>{t('iconLabel')}</legend>
            <div className="category-icons">
              {PREDEFINED_ICONS.map(icon => (
                <button key={icon.id} type="button" title={icon.name} className="collection-icon"
                  aria-pressed={form.icon === icon.id} onClick={() => updateForm('icon', icon.id)}>{icon.icon}</button>
              ))}
            </div>
          </fieldset>
          <div className="category-options">
            <Input id="category-order" label={t('sortOrderLabel')} type="number" value={form.sort_order}
              onChange={e => updateForm('sort_order', e.target.value)} placeholder={t('sortOrderHint')} />
            <Input id="category-color" label={t('colorLabel')} value={form.color}
              onChange={e => updateForm('color', e.target.value)} placeholder="#ff6b35" />
            <input type="color" aria-label={zh ? '选择颜色' : 'Pick color'} value={/^#[0-9a-f]{6}$/i.test(form.color) ? form.color : '#ff6b35'}
              onChange={e => updateForm('color', e.target.value)} />
          </div>
        </div>
      </Modal>

      <ConfirmDialog open={!!deleteTarget} onClose={() => setDeleteTarget(null)} onConfirm={handleDelete}
        title={t('deleteMediaCategoryTitle')}
        message={zh ? `删除「${deleteTarget?.name}」？其中的 ${deleteTarget?.media_count} 项资源将转到「${other}」，文件会保留。`
          : `Delete “${deleteTarget?.name}”? Its ${deleteTarget?.media_count} assets will move to ${other} and remain available.`}
        variant="danger" confirmText={t('delete')} />
    </>
  );
}
