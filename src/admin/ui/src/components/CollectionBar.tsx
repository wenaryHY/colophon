import { useI18n } from '../i18n';
import { Button } from './Button';
import { IconTrash2 } from './Icons';

export function CollectionBar({ count, total, onToggleAll, onClear, onDelete, publish, busy }: {
  count: number;
  total: number;
  onToggleAll: () => void;
  onClear: () => void;
  onDelete: () => void;
  publish?: { pending: boolean; label: string; onClick: () => void };
  busy: boolean;
}) {
  const { t, format } = useI18n();
  if (total === 0) return null;
  return (
    <div className="collection-selection" data-selected={count > 0}>
      <label className="collection-check">
        <input type="checkbox" checked={count === total} disabled={busy} onChange={onToggleAll}
          ref={input => { if (input) input.indeterminate = count > 0 && count < total; }} />
        {t('selectAll')}
      </label>
      {count > 0 && (
        <>
          <span role="status">{format('selectedCount', { count })}</span>
          <div className="collection-selection-actions">
            <Button size="sm" variant="ghost" disabled={busy} onClick={onClear}>{t('cancel')}</Button>
            {publish && <Button size="sm" disabled={busy} loading={publish.pending} onClick={publish.onClick}>{publish.label}</Button>}
            <Button size="sm" variant="danger" disabled={busy} loading={busy && !publish?.pending} onClick={onDelete}><IconTrash2 size={14} />{t('batchDelete')}</Button>
          </div>
        </>
      )}
    </div>
  );
}
