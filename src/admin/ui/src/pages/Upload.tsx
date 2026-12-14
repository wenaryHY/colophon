import { useUploadLimit } from '../hooks/useUploadLimit';
import { videoMarkup } from '../lib/video';
import { useRef, useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { useQuery, useMutation } from '@tanstack/react-query';
import { apiData, paginationPages, API, API_PREFIX, getQueryClient, getAccessToken } from '../lib/api';
import type { MediaItem, PaginatedResponse } from '../types';
import { PageHeader } from '../components/PageHeader';
import { Button } from '../components/Button';
import { Modal } from '../components/Modal';
import { Pagination } from '../components/Pagination';
import { useToast } from '../contexts/ToastContext';
import { useMediaCategories } from '../hooks/useMediaCategories';
import { useI18n } from '../i18n';
import { IconUpload, IconCopy, IconTrash2, IconSearch, IconEdit2, IconFolder } from '../components/Icons';
import { ConfirmDialog } from '../components/ConfirmDialog';
import './library.css';

type Asset = MediaItem & { conversion_status?: string };

function formatFileSize(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  return bytes < 1048576 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1048576).toFixed(1)} MB`;
}

export default function Upload() {
  const { t, lang } = useI18n();
  const zh = lang === 'zh';
  const toast = useToast();
  const limit = useUploadLimit();
  const { categories } = useMediaCategories();
  const [params, setParams] = useSearchParams();
  const category = params.get('category') || '';
  const fileInputRef = useRef<HTMLInputElement>(null);
  const [result, setResult] = useState<{ success: boolean; message: string } | null>(null);
  const [dragOver, setDragOver] = useState(false);
  const [page, setPage] = useState(1);
  const [kind, setKind] = useState('');
  const [keyword, setKeyword] = useState('');
  const [previewId, setPreviewId] = useState('');
  const [renameValue, setRenameValue] = useState('');
  const [uploading, setUploading] = useState(false);
  const [progress, setProgress] = useState(0);
  const [uploadingFileName, setUploadingFileName] = useState('');
  const [uploadingFileSize, setUploadingFileSize] = useState(0);
  const [deleteTarget, setDeleteTarget] = useState<Asset[]>([]);
  const [selected, setSelected] = useState<string[]>([]);

  const { data: payload, isLoading, isError, refetch } = useQuery({
    queryKey: ['media', { page, kind, category, keyword }],
    queryFn: () => {
      const query = new URLSearchParams({ page: String(page), page_size: '15' });
      if (kind) query.set('kind', kind);
      if (category) query.set('category', category);
      if (keyword.trim()) query.set('keyword', keyword.trim());
      return apiData<PaginatedResponse<Asset>>(`/admin/media?${query}`);
    },
    refetchInterval: query => query.state.dataUpdateCount < 12 && query.state.data?.items.some(item => item.conversion_status === 'pending') ? 3000 : false,
  });

  const items = payload?.items ?? [];
  const pages = payload ? paginationPages(payload) : 1;
  const checked = items.filter(item => selected.includes(item.id));
  const preview = items.find(item => item.id === previewId);
  const invalidateMedia = () => Promise.all(['media', 'mediaCategories'].map(key =>
    getQueryClient().invalidateQueries({ queryKey: [key] })));
  function changePage(next: number) {
    setPage(next);
    setSelected([]);
  }

  const manage = useMutation({
    mutationFn: async ({ targets, moveTo }: { targets: Asset[]; moveTo?: string }) => {
      const failed: string[] = [];
      for (const item of targets) {
        const path = '/admin/media/' + item.id;
        try {
          if (moveTo === undefined) await apiData(path, { method: 'DELETE' });
          else await apiData(path + '/category', { method: 'PATCH', body: JSON.stringify({ category: moveTo || null }) });
        } catch { failed.push(item.id); }
      }
      return failed;
    },
    onSuccess: async (failed, { targets, moveTo }) => {
      setSelected(current => current.filter(id => !targets.some(item => item.id === id) || failed.includes(id)));
      const done = targets.length - failed.length;
      if (failed.length) toast(zh ? `${failed.length} 项操作失败` : `${failed.length} failed`, 'error');
      else toast(moveTo === undefined ? t('deleteMediaSuccess') : zh ? '分类已更新' : 'Category updated', 'success');
      if (page > 1 && done === items.length && (moveTo === undefined || (category && moveTo !== category))) changePage(page - 1);
      await invalidateMedia();
    },
  });
  const rename = useMutation({
    mutationFn: (id: string) => apiData('/admin/media/' + id, {
      method: 'PATCH', body: JSON.stringify({ name: renameValue.trim() }),
    }),
    onSuccess: () => { setPreviewId(''); toast(t('renameSuccess'), 'success'); void invalidateMedia(); },
    onError: (error) => toast(error.message || t('renameFailed'), 'error'),
  });

  async function copy(url: string) {
    try {
      await navigator.clipboard.writeText(new URL(url, window.location.origin).href);
      toast(t('copySuccess'), 'success');
    } catch { toast(t('copyFailed'), 'error'); }
  }

  function doUpload(file: File) {
    return new Promise<void>((resolve) => {
      const xhr = new XMLHttpRequest();
      const fd = new FormData();
      fd.append('file', file);
      if (category) {
        fd.append('category', category);
      }
      setResult(null);
      setUploading(true);
      setProgress(0);
      setUploadingFileName(file.name);
      setUploadingFileSize(file.size);

      // 真实上传进度（XMLHttpRequest 的 upload.onprogress 提供分块进度）
      xhr.upload.onprogress = (e: ProgressEvent) => {
        if (e.lengthComputable) {
          setProgress(Math.round((e.loaded / e.total) * 100));
        }
      };

      xhr.onload = () => {
        setUploading(false);
        setUploadingFileName('');
        setUploadingFileSize(0);
        if (xhr.status >= 200 && xhr.status < 300) {
          try {
            const json = JSON.parse(xhr.responseText);
            if (json.code !== 0) {
              const msg = json.message || t('uploadFailed');
              setResult({ success: false, message: msg });
              toast(msg, 'error');
            } else {
              const newItem: MediaItem = json.data;
              setResult({ success: true, message: newItem.public_url });
              toast(t('uploadSuccess'), 'success');
            }
          } catch {
            setResult({ success: false, message: t('uploadFailed') });
            toast(t('uploadFailed'), 'error');
          }
        } else {
          let msg = t('uploadFailed');
          try {
            const errJson = JSON.parse(xhr.responseText);
            if (errJson.message) msg = errJson.message;
          } catch { /* use default message */ }
          setResult({ success: false, message: msg });
          toast(msg, 'error');
        }
        if (fileInputRef.current) fileInputRef.current.value = '';
        resolve();
      };

      xhr.onerror = () => {
        setUploading(false);
        setUploadingFileName('');
        setUploadingFileSize(0);
        const msg = t('uploadFailed');
        setResult({ success: false, message: msg });
        toast(msg, 'error');
        if (fileInputRef.current) fileInputRef.current.value = '';
        resolve();
      };

      xhr.upload.onerror = () => {
        // 上传阶段网络错误，onerror 后续也会触发，这里只做提示
        setProgress(0);
      };

      xhr.open('POST', `${API}${API_PREFIX}/admin/media`);
      const token = getAccessToken();
      if (token) xhr.setRequestHeader('Authorization', 'Bearer ' + token);
      xhr.send(fd);
    });
  }

  function insertIntoEditor(url: string) {
    const insertFn = window.colophonInsertMarkdown;
    if (!insertFn) { toast(t('openEditorFirst'), 'error'); return; }
    const isImage = /\.(jpg|jpeg|png|gif|webp|svg)$/i.test(url);
    const text = /\.(mp4|webm)$/i.test(url) ? `\n\n${videoMarkup(url)}\n\n` : isImage ? `\n![](${url})\n` : `\n[文件](${url})\n`;
    insertFn(text);
    toast(t('insertedToEditor'), 'success');
  }

  async function upload(files: FileList | null) {
    if (!files || uploading) return;
    for (const file of Array.from(files)) {
      const error = limit.error(file);
      if (error) toast(file.name + ' · ' + error, 'error');
      else await doUpload(file);
    }
    if (fileInputRef.current) fileInputRef.current.value = '';
    changePage(1);
    await invalidateMedia();
  }

  function categoryOptions() {
    return categories.map(c => <option key={c.id} value={c.slug}>{c.name}</option>);
  }

  return (
    <>
      <PageHeader title={zh ? '媒体库' : 'Media library'}
        subtitle={payload && (zh ? `共 ${payload.pagination.total} 项资源` : `${payload.pagination.total} assets`)}
        actions={<Button disabled={uploading} onClick={() => fileInputRef.current?.click()}>
          <IconUpload size={16} />{zh ? '上传媒体' : 'Upload'}
        </Button>} />
      <input ref={fileInputRef} type="file" multiple hidden accept={limit.accept} onChange={e => void upload(e.target.files)} />
      <button className="library-drop" data-drag={dragOver} disabled={uploading}
        onDragOver={e => { e.preventDefault(); setDragOver(true); }} onDragLeave={() => setDragOver(false)}
        onDrop={e => { e.preventDefault(); setDragOver(false); void upload(e.dataTransfer.files); }}
        onClick={() => fileInputRef.current?.click()}>
        <IconUpload size={22} />
        {uploading ? <>
          <span>{uploadingFileName} · {formatFileSize(uploadingFileSize)} · {progress}%</span>
          <progress value={progress} max={100} />
        </> : <span>{t('uploadAreaTitle')}<small>{limit.types} · {limit.hint}</small></span>}
      </button>
      {result && !uploading && <div className="library-result" role="status">
        {result.success ? <>
          <a target="_blank" rel="noreferrer" href={result.message}>{result.message}</a>
          <button className="collection-quiet" onClick={() => void copy(result.message)}>{t('copyLink')}</button>
          <button className="collection-quiet" onClick={() => insertIntoEditor(result.message)}>{t('insertToEditor')}</button>
        </> : result.message}
      </div>}
      <div className="collection-filters library-filters">
        <label className="collection-search">
          <IconSearch /><input type="search" placeholder={t('searchFilePlaceholder')} aria-label={t('searchFilePlaceholder')}
            value={keyword} onChange={e => { setKeyword(e.target.value); changePage(1); }} />
        </label>
        <select className="collection-filter-select" aria-label={t('allTypes')} value={kind}
          onChange={e => { setKind(e.target.value); changePage(1); }}>
          <option value="">{t('allTypes')}</option>
          <option value="image">{t('imageType')}</option>
          <option value="audio">{t('audioType')}</option>
          <option value="video">{t('videoType')}</option>
          <option value="file">{t('mediaFileType')}</option>
        </select>
        <Link className="collection-quiet" to="/media-categories"><IconFolder />{t('mediaCategoriesTitle')}</Link>
      </div>
      <div className="library-tabs" role="group" aria-label={t('allCategories')}>
        {[{ slug: '', name: zh ? '全部' : 'All' }, ...categories].map(c => (
          <button key={c.slug} className="collection-quiet" aria-pressed={category === c.slug}
            onClick={() => { setParams(c.slug ? { category: c.slug } : {}); changePage(1); }}>{c.name}</button>
        ))}
      </div>
      {!!checked.length && <div className="collection-selection" data-selected="true">
        <label className="collection-check"><input type="checkbox" disabled={manage.isPending} checked={checked.length === items.length}
          onChange={e => setSelected(e.target.checked ? items.map(i => i.id) : [])} />{t('selectAll')}</label>
        <span role="status">{zh ? `已选 ${checked.length} 项` : `${checked.length} selected`}</span>
        <select className="collection-filter-select" value="" disabled={manage.isPending} aria-label={zh ? '批量归类' : 'Move selected'}
          onChange={e => manage.mutate({ targets: checked, moveTo: e.target.value })}>
          <option value="" disabled>{zh ? '批量归类' : 'Move selected'}</option>{categoryOptions()}
        </select>
        <div className="collection-selection-actions">
          <Button variant="ghost" size="sm" disabled={manage.isPending} onClick={() => setSelected([])}>{t('cancel')}</Button>
          <Button variant="danger" size="sm" disabled={manage.isPending} onClick={() => setDeleteTarget(checked)}>{t('batchDelete')}</Button>
        </div>
      </div>}
      {isLoading ? <p role="status">{t('loading')}</p> : isError ? <Button onClick={() => void refetch()}>{t('loadMediaFailed')}</Button>
        : !items.length ? <p className="collection-empty">{t('noMediaFiles')}</p> : (
          <ul className="library-grid">
            {items.map(item => (
              <li className="media-tile" key={item.id} data-selected={selected.includes(item.id)}>
                <button className="media-preview" aria-label={item.original_name}
                  onClick={() => { setPreviewId(item.id); setRenameValue(item.original_name); }}>
                  {item.kind === 'image' ? <img src={item.public_url} loading="lazy" alt="" /> : <span aria-hidden="true">{item.kind === 'video' ? '▶' : item.kind === 'file' ? '↓' : '♫'}</span>}
                </button>
                <label className="media-check">
                  <input type="checkbox" checked={selected.includes(item.id)} disabled={manage.isPending} aria-label={item.original_name}
                    onChange={e => setSelected(e.target.checked ? [...selected, item.id] : selected.filter(id => id !== item.id))} />
                </label>
                <div className="library-info">
                  <div><strong title={item.original_name}>{item.original_name}</strong>
                    <small>{item.kind === 'image' ? t('imageLabel') : item.kind === 'video' ? t('videoType') : item.kind === 'file' ? t('mediaFileType') : t('audioLabel')} · {formatFileSize(item.size_bytes)}
                      {item.conversion_status === 'converted' && ' · WebP'}
                      {item.conversion_status === 'pending' && ' · ' + t('processing')}
                    </small>
                  </div>
                  <button className="collection-icon" title={t('copyLink')} onClick={() => void copy(item.public_url)}><IconCopy size={17} /></button>
                  <button className="collection-icon collection-danger" title={zh ? '删除媒体' : 'Delete media'} disabled={manage.isPending}
                    onClick={() => setDeleteTarget([item])}><IconTrash2 /></button>
                </div>
                <div className="library-tools">
                  <select aria-label={t('mediaCategoriesTitle') + ' · ' + item.original_name} value={item.category || ''}
                    disabled={manage.isPending} onChange={e => manage.mutate({ targets: [item], moveTo: e.target.value })}>
                    <option value="">{t('noCategory')}</option>{categoryOptions()}
                  </select>
                  <button className="collection-icon" title={t('renameAction')}
                    onClick={() => { setPreviewId(item.id); setRenameValue(item.original_name); }}><IconEdit2 /></button>
                  <button className="collection-quiet" onClick={() => insertIntoEditor(item.public_url)}>{t('insertAction')}</button>
                </div>
              </li>
            ))}
          </ul>
        )}
      <Pagination page={page} pages={pages} onPageChange={changePage} />
      {preview && <Modal open title={preview.original_name} width="740px" onClose={() => setPreviewId('')}
        actions={<>
          <Button variant="ghost" onClick={() => void copy(preview.public_url)}>{t('copyLink')}</Button>
          <Button disabled={!renameValue.trim() || preview.original_name === renameValue.trim()} loading={rename.isPending}
            onClick={() => rename.mutate(preview.id)}>{t('save')}</Button>
        </>}>
        <div className="asset-detail">
          {preview.kind === 'file' ? <strong>{preview.original_name}</strong> : preview.kind === 'image' ? <img src={preview.public_url} alt={preview.original_name} /> : preview.kind === 'video' ? <video controls playsInline preload="metadata" src={preview.public_url} /> : <audio controls src={preview.public_url} />}
          <a href={preview.public_url} target="_blank" rel="noreferrer">{preview.mime_type} · {formatFileSize(preview.size_bytes)} ↗</a>
          <label>{t('renameAction')}<input value={renameValue} onChange={e => setRenameValue(e.target.value)}
            onKeyDown={e => {
              if (e.key === 'Enter' && !e.nativeEvent.isComposing && renameValue.trim() && !rename.isPending) rename.mutate(preview.id);
            }} /></label>
        </div>
      </Modal>}
      <ConfirmDialog open={!!deleteTarget.length} onClose={() => setDeleteTarget([])}
        onConfirm={() => manage.mutate({ targets: deleteTarget })} title={zh ? '删除媒体' : 'Delete media'}
        message={deleteTarget.length === 1 ? deleteTarget[0].original_name + ' · ' + t('deleteMediaConfirm')
          : zh ? `确定删除选中的 ${deleteTarget.length} 个文件？` : `Delete ${deleteTarget.length} files?`}
        confirmText={t('delete')} />
    </>
  );
}
