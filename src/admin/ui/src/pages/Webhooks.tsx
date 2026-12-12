import { useState, useCallback } from 'react';
import { useQuery, useMutation } from '@tanstack/react-query';
import { apiData, API_PREFIX, getQueryClient } from '../lib/api';
import { useI18n } from '../i18n';
import { useToast } from '../contexts/ToastContext';
import { PageHeader } from '../components/PageHeader';
import { Button } from '../components/Button';
import { Webhook as WebhookIcon, Plus, Pencil, Trash2, Copy } from 'lucide-react';
import './integrations.css';
import { Modal } from '../components/Modal';
import { ConfirmDialog } from '../components/ConfirmDialog';
import type {
  Webhook,
  WebhookDelivery,
  CreateWebhookRequest,
  UpdateWebhookRequest,
} from '../types';

function localTime(value: string, lang: string) {
  const utc = value.includes('T') ? value : value.replace(' ', 'T') + 'Z';
  return new Date(utc).toLocaleString(lang, {dateStyle: 'medium', timeStyle: 'short'});
}

function WebhookForm({
  initial,
  onSubmit,
  onCancel,
  saving,
}: {
  initial?: Webhook;
  onSubmit: (data: CreateWebhookRequest | UpdateWebhookRequest) => void;
  onCancel: () => void;
  saving: boolean;
}) {
  const { t, lang } = useI18n();
  const zh = lang === 'zh';
  const isEdit = !!initial;

  const [name, setName] = useState(initial?.name ?? '');
  const [url, setUrl] = useState(initial?.url ?? '');
  const [events, setEvents] = useState(initial?.events ?? 'post.after_publish');
  const [secret, setSecret] = useState(initial?.secret ?? '');
  const [enabled, setEnabled] = useState(isEdit ? initial!.enabled === 1 : true);
  const [maxRetries, setMaxRetries] = useState(isEdit ? String(initial!.max_retries) : '3');

  const handleSubmit = () => {
    const base = {
      name: name.trim(),
      url: url.trim(),
      events: events.trim() || 'post.after_publish',
      enabled,
      max_retries: Math.max(0, Math.min(5, Number(maxRetries))),
    };
    onSubmit({ ...base, secret: secret.trim() || (initial?.secret ? '' : undefined) });
  };

  return <form className="integration-form" onSubmit={e => {e.preventDefault(); if (!saving) handleSubmit();}}>
    <label>{t('webhookName')}<input required value={name} onChange={e => setName(e.target.value)} /></label>
    <label>{t('webhookUrl')}<input required type="url" pattern="https?://.+" placeholder={t('webhookUrlPlaceholder')} value={url} onChange={e => setUrl(e.target.value)} /></label>
    <label>{t('webhookEvents')}<input value={events} onChange={e => setEvents(e.target.value)} />
      <small>{zh ? '多个事件用英文逗号分隔，例如 ' : 'Comma-separated events, e.g. '}{t('webhookEventsPlaceholder')}</small></label>
    <label>{t('webhookSecret')}<input type="password" autoComplete="new-password" placeholder={t('webhookSecretPlaceholder')} value={secret} onChange={e => setSecret(e.target.value)} />
      {initial?.secret && <small>{zh ? '清空并保存会移除签名。' : 'Clear and save to remove signing.'}</small>}</label>
    <label>{t('webhookMaxRetries')}<input type="number" required min={0} max={5} value={maxRetries} onChange={e => setMaxRetries(e.target.value)} /></label>
    <div className="integration-line">
      <button type="button" role="switch" className="integration-switch" aria-label={t('webhookEnabled')} aria-checked={enabled} onClick={() => setEnabled(!enabled)} />
      {enabled ? t('webhookEnabled') : (zh ? '已停用' : 'Disabled')}
    </div>
    <div className="integration-actions">
      <Button type="button" variant="ghost" disabled={saving} onClick={onCancel}>{t('cancel')}</Button>
      <Button type="submit" loading={saving} disabled={!name.trim() || !url.trim()}>{t('save')}</Button>
    </div>
  </form>;
}

function DeliveriesPanel({
  webhookId,
  webhookName,
  onClose,
}: {
  webhookId: string;
  webhookName: string;
  onClose: () => void;
}) {
  const { t, lang } = useI18n();
  const zh = lang === 'zh';
  const [page, setPage] = useState(1);
  const pageSize = 15;

  const { data: deliveriesResp, isLoading, error, refetch, isFetching } = useQuery({
    queryKey: ['webhookDeliveries', webhookId, page],
    queryFn: () =>
      apiData<{
        items: WebhookDelivery[];
        total: number;
        page: number;
        page_size: number;
      }>(`${API_PREFIX}/admin/webhooks/${webhookId}/deliveries?page=${page}&page_size=${pageSize}`),
    staleTime: 0,
  });

  const deliveries = deliveriesResp?.items ?? [];
  const total = deliveriesResp?.total ?? 0;
  const totalPages = Math.max(1, Math.ceil(total / pageSize));
  return <div className="integration-form">
    <div className="integration-line"><strong>{webhookName} · {total}</strong>
      <Button size="sm" variant="ghost" disabled={isFetching} onClick={() => refetch()}>{zh ? '刷新' : 'Refresh'}</Button>
    </div>
    {error ? <p role="alert">{error.message}</p> : isLoading ? t('loading') : !deliveries.length && t('webhookNoDeliveries')}
    {deliveries.map(d => <article className="integration-copy" key={d.id}>
      <div className="integration-line">
        <span className="integration-chip" data-tone={d.success ? 'success' : 'error'}>{d.success ? t('webhookStatusSuccess') : t('webhookStatusFailed')}</span>
        <code>{d.event}</code>
      </div>
      <p>{d.response_status != null && 'HTTP ' + d.response_status + ' · '}{d.duration_ms != null && d.duration_ms + ' ms · '}{localTime(d.created_at, lang)}</p>
      {!d.success && d.response_body && <div className="integration-error">{d.response_body.slice(0, 300)}</div>}
    </article>)}
    {totalPages > 1 && <div className="integration-line">
      <Button variant="ghost" disabled={page <= 1} onClick={() => setPage(page - 1)}>{t('prev')}</Button>
      {page} / {totalPages}
      <Button variant="ghost" disabled={page >= totalPages} onClick={() => setPage(page + 1)}>{t('next')}</Button>
    </div>}
    <div className="integration-actions"><Button variant="ghost" onClick={onClose}>{t('close')}</Button></div>
  </div>;
}

export default function Webhooks() {
  const { t, lang } = useI18n();
  const zh = lang === 'zh';
  const toast = useToast();
  const [showForm, setShowForm] = useState(false);
  const [editTarget, setEditTarget] = useState<Webhook | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<Webhook | null>(null);
  const [deliveryTarget, setDeliveryTarget] = useState<Webhook | null>(null);

  const { data: webhooks, isLoading, error } = useQuery({
    queryKey: ['webhooks'],
    queryFn: () => apiData<Webhook[]>(`${API_PREFIX}/admin/webhooks`),
    staleTime: 0,
  });

  const createMutation = useMutation({
    mutationFn: (data: CreateWebhookRequest) =>
      apiData<Webhook>(`${API_PREFIX}/admin/webhooks`, {
        method: 'POST',
        body: JSON.stringify(data),
      }),
    onSuccess: async () => {
      await getQueryClient().invalidateQueries({ queryKey: ['webhooks'] });
      setShowForm(false);
      setEditTarget(null);
      toast(t('createSuccess'), 'success');
    },
    onError: (e) => toast(e instanceof Error ? e.message : t('createFailed'), 'error'),
  });

  const updateMutation = useMutation({
    mutationFn: ({ id, data }: { id: string; data: UpdateWebhookRequest }) =>
      apiData<Webhook>(`${API_PREFIX}/admin/webhooks/${id}`, {
        method: 'PATCH',
        body: JSON.stringify(data),
      }),
    onSuccess: async () => {
      await getQueryClient().invalidateQueries({ queryKey: ['webhooks'] });
      setShowForm(false);
      setEditTarget(null);
      toast(t('updateSuccess'), 'success');
    },
    onError: (e) => toast(e instanceof Error ? e.message : t('updateFailed'), 'error'),
  });

  const deleteMutation = useMutation({
    mutationFn: (id: string) =>
      apiData(`${API_PREFIX}/admin/webhooks/${id}`, { method: 'DELETE' }),
    onSuccess: async () => {
      await getQueryClient().invalidateQueries({ queryKey: ['webhooks'] });
      setDeleteTarget(null);
      toast(t('deleteSuccess'), 'success');
    },
    onError: (e) => toast(e instanceof Error ? e.message : t('deleteFailed'), 'error'),
  });

  const handleFormSubmit = useCallback(
    (data: CreateWebhookRequest | UpdateWebhookRequest) => {
      if (editTarget) {
        updateMutation.mutate({ id: editTarget.id, data: data as UpdateWebhookRequest });
      } else {
        createMutation.mutate(data as CreateWebhookRequest);
      }
    },
    [editTarget, createMutation, updateMutation],
  );

  const handleEdit = (w: Webhook) => {
    setEditTarget(w);
    setShowForm(true);
  };

  const handleCreate = () => {
    setEditTarget(null);
    setShowForm(true);
  };

  const busy = createMutation.isPending || updateMutation.isPending;
  const copySecret = async (secret: string) => {
    try {
      await navigator.clipboard.writeText(secret);
      toast(t('copySuccess'), 'success');
    } catch { toast(t('copyFailed'), 'error'); }
  };

  return (
    <div>
      <PageHeader title="Webhooks" subtitle={zh ? '将站点事件发送到外部服务，跟踪每次投递结果。' : 'Send site events to external services and track delivery.'}
        actions={<Button disabled={busy} onClick={handleCreate}><Plus size={17}/>{t('webhookCreate')}</Button>} />
      <div className="integration-list">
        {error ? <p role="alert">{error.message}</p> : isLoading ? t('loading') : !webhooks?.length && <p className="integration-note">{t('noData')}</p>}
        {webhooks?.map(w => <article key={w.id} className="integration-row">
          <div className="integration-mark"><WebhookIcon /></div>
          <div className="integration-copy">
            <div className="integration-line"><h2>{w.name}</h2>
              <span className="integration-chip" data-tone={w.last_error ? 'error' : w.last_triggered_at ? 'success' : undefined}>
                {w.last_error ? t('webhookStatusFailed') : w.last_triggered_at ? t('webhookStatusSuccess') : (zh ? '暂无投递' : 'No deliveries')}
              </span>
            </div>
            <p>{w.url}</p>
            <div className="integration-line">
              {Array.from(new Set(w.events.split(',').map(s => s.trim()).filter(Boolean))).map(ev => <span key={ev} className="integration-chip">{ev}</span>)}
              {w.secret && <button className="collection-quiet" onClick={() => copySecret(w.secret!)} aria-label={zh ? '复制签名密钥' : 'Copy secret'}><Copy size={14}/>HMAC ••••</button>}
            </div>
            {w.last_triggered_at && <p>{t('webhookLastTriggered')} · {localTime(w.last_triggered_at, lang)}</p>}
            {w.last_error && <p className="integration-error">{w.last_error.slice(0, 300)}</p>}
          </div>
          <div className="integration-actions">
            <Button variant="ghost" onClick={() => setDeliveryTarget(w)}>{t('webhookDeliveries')}</Button>
            <button className="collection-quiet" aria-label={t('webhookEdit')} disabled={busy} onClick={() => handleEdit(w)}><Pencil size={17}/></button>
            <button className="collection-quiet" aria-label={t('delete')} disabled={busy} onClick={() => setDeleteTarget(w)}><Trash2 size={17}/></button>
            <button className="integration-switch" role="switch" aria-label={w.name} aria-checked={w.enabled === 1} disabled={busy}
              onClick={() => updateMutation.mutate({id:w.id, data:{enabled: w.enabled !== 1}})} />
          </div>
        </article>)}
      </div>

      {/* 创建/编辑弹窗 */}
      {showForm && (
        <Modal
          open={showForm}
          onClose={() => {
            if (busy) return;
            setShowForm(false);
            setEditTarget(null);
          }}
          title={editTarget ? t('webhookEdit') : t('webhookCreate')}
        >
          <WebhookForm
            initial={editTarget ?? undefined}
            onSubmit={handleFormSubmit}
            onCancel={() => {
              setShowForm(false);
              setEditTarget(null);
            }}
            saving={createMutation.isPending || updateMutation.isPending}
          />
        </Modal>
      )}

      {/* 删除确认 */}
      {deleteTarget && (
        <ConfirmDialog
          open={!!deleteTarget}
          onClose={() => setDeleteTarget(null)}
          onConfirm={() => deleteMutation.mutate(deleteTarget.id)}
          message={t('confirmDelete') + ' · ' + deleteTarget.name}
        />
      )}

      {/* 投递记录弹窗 */}
      {deliveryTarget && (
        <Modal
          open={!!deliveryTarget}
          onClose={() => setDeliveryTarget(null)}
          title={t('webhookDeliveries')}
        >
          <DeliveriesPanel
            webhookId={deliveryTarget.id}
            webhookName={deliveryTarget.name}
            onClose={() => setDeliveryTarget(null)}
          />
        </Modal>
      )}
    </div>
  );
}
