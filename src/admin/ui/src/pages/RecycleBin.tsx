import { useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { useQuery, useMutation } from '@tanstack/react-query';
import { listTrash, restoreTrashItem, purgeTrashItem, purgeExpiredTrash, getQueryClient } from '../lib/api';
import type { TrashItem } from '../types';
import { PageHeader } from '../components/PageHeader';
import { Button } from '../components/Button';
import { Modal } from '../components/Modal';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';
import './integrations.css';
import './recycle.css';

const types: Record<string, string> = {
  post: 'tabPost', category: 'tabCategory', tag: 'tabTag',
  media: 'tabMedia', media_category: 'tabMediaCategory', comment: 'tabComment',
};
type Action = { kind: 'restore' | 'purge' | 'expired'; rows: TrashItem[] };
const idOf = (item: TrashItem) => item.item_type + ':' + item.id;

export default function RecycleBin() {
  const toast = useToast();
  const { t, format, lang } = useI18n();
  const zh = lang === 'zh';
  const [params, setParams] = useSearchParams();
  const tab = params.get('tab') || '';
  const [selected, select] = useState(new Set<string>());
  const [preview, inspect] = useState<TrashItem | null>(null);
  const [action, confirm] = useState<Action | null>(null);
  const { data: items = [], error, isLoading, refetch } = useQuery({
    queryKey: ['trash', 'all'], queryFn: () => listTrash(), staleTime: 0,
  });
  const rows = tab ? items.filter(i => i.item_type === tab) : items;
  const checked = rows.filter(i => selected.has(idOf(i)));
  const run = useMutation({
    mutationFn: async ({kind, rows}: Action) => {
      if (kind === 'expired') await purgeExpiredTrash();
      const failed = new Set<string>();
      for (const row of rows) {
        try {
          await (kind === 'restore' ? restoreTrashItem : purgeTrashItem)(row.item_type, row.id);
        } catch { failed.add(idOf(row)); }
      }
      return failed;
    },
    onSuccess: async (failed, {kind, rows}) => {
      select(failed);
      if (failed.size) toast(zh ? `${failed.size} 项未完成，已保留选择，请检查后重试` : `${failed.size} failed. Check selected items before retrying.`, 'error');
      else toast(kind === 'expired' ? t('purgeExpiredSuccess') : format(kind === 'restore' ? 'recycleBatchRestoreSuccess' : 'recycleBatchPurgeSuccess', {count: rows.length}), 'success');
      await getQueryClient().invalidateQueries();
    },
    onError: e => toast(e.message, 'error'),
  });
  const busy = run.isPending;
  const restore = action?.kind === 'restore';
  const expired = action?.kind === 'expired';
  const count = action?.rows.length ?? 0;
  const meta = (i: TrashItem) => <>
    <span className="integration-chip" data-tone="iris">{t(types[i.item_type] ?? i.item_type)}</span>
    <span className="integration-chip" data-tone={i.expires_in_days <= 3 ? 'error' : undefined}>
      {i.expires_in_days <= 0 ? t('expired') : format('daysUntilDelete', {count: i.expires_in_days})}
    </span>
  </>;
  return <section>
    <PageHeader title={t('recycleBinTitle')} subtitle={format('recycleBinCount', {count:items.length})}
      actions={<Button variant="ghost" disabled={busy || !items.length} onClick={() => confirm({kind:'expired',rows:[]})}>{t('purgeExpired')}</Button>} />
    <div className="trash-tabs collection-segments">
      {Object.entries({'':'tabAll', ...types}).map(([key, label]) =>
        <button key={key} disabled={busy} aria-pressed={tab === key} onClick={() => {select(new Set()); setParams(key ? {tab:key} : {});}}>
          {t(label)} · {key ? items.filter(item => item.item_type === key).length : items.length}
        </button>)}
    </div>
    {error ? <button className="collection-quiet" onClick={() => refetch()}>{error.message} · {zh ? '重试' : 'Retry'}</button>
      : isLoading ? t('loading') : !rows.length ? <p className="integration-note">{t('recycleBinEmpty')}</p>
      : <>
        <div className="collection-selection" data-selected={!!checked.length}>
          <label className="collection-check"><input type="checkbox" disabled={busy}
            checked={checked.length === rows.length} ref={el => {if(el) el.indeterminate = !!checked.length && checked.length < rows.length;}}
            onChange={e => select(new Set(e.target.checked ? rows.map(idOf) : []))}/>
            {zh ? '全选' : 'Select all'} · {checked.length}/{rows.length}</label>
          {checked.length > 0 && <div className="integration-line">
            <Button variant="ghost" disabled={busy} onClick={() => confirm({kind:'restore', rows:checked})}>{t('batchRestore')}</Button>
            <Button variant="danger" disabled={busy} onClick={() => confirm({kind:'purge', rows:checked})}>{t('batchPurge')}</Button>
          </div>}
        </div>
        <div className="trash-list" aria-busy={busy}>
          {rows.map(i => <article key={idOf(i)} className="integration-row">
            <label className="collection-check"><input type="checkbox" aria-label={i.name} disabled={busy} checked={selected.has(idOf(i))}
              onChange={e => { const next = new Set(selected); if(e.target.checked) next.add(idOf(i)); else next.delete(idOf(i)); select(next); }}/></label>
            <div className="integration-copy">
              <div className="integration-line">{meta(i)}</div>
              <h2><button className="collection-title" onClick={() => inspect(i)}>{i.name}</button></h2>
              <code>{i.subtitle && i.subtitle + ' · '}{t('deletedAtLabel')} {i.deleted_at.replace('T',' ').slice(0,16)}</code>
            </div>
            <div className="integration-actions">
              <Button variant="ghost" disabled={busy} onClick={() => confirm({kind:'restore',rows:[i]})}>{t('restoreItem')}</Button>
              <button className="collection-quiet integration-chip" data-tone="error" disabled={busy} onClick={() => confirm({kind:'purge',rows:[i]})}>{t('purgeItem')}</button>
            </div>
          </article>)}
        </div>
      </>}
    {preview && <Modal open title={t('previewTitle')} onClose={() => inspect(null)}>
      <div className="integration-copy"><div className="integration-line">{meta(preview)}</div>
        <h2>{preview.name}</h2><p>{preview.subtitle}</p><p>{t('deletedAtLabel')} · {preview.deleted_at}</p></div>
    </Modal>}
    {action && <ConfirmDialog open onClose={() => confirm(null)} variant={restore ? 'info' : 'danger'}
      onConfirm={() => run.mutate(action)}
      title={expired ? t('purgeExpired') : t(restore ? 'restoreTitle' : 'purgeTitle')}
      message={expired ? (zh ? '永久删除所有分类下已过期的内容？此操作无法撤销。' : 'Permanently delete expired items across all types? This cannot be undone.')
        : count === 1 ? format(restore ? 'restoreMessage' : 'purgeMessage', {name:action.rows[0].name})
        : format(restore ? 'batchRestoreMessage' : 'batchPurgeMessage', {count})}
      confirmText={expired ? t('purgeExpired') : t(restore ? 'restoreConfirm' : 'purgeConfirm')} />}
  </section>;
}
