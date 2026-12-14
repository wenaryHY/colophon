import { scopeLabels } from '../i18n/dict/scopes';
import { Copy, Pencil, Plus, KeyRound } from 'lucide-react';
import './integrations.css';
import { useState } from 'react';
import { useQuery, useMutation } from '@tanstack/react-query';
import { apiData, API_PREFIX, getQueryClient } from '../lib/api';
import type { ApiKeyListItem, CreateApiKeyResponse } from '../types';
import { PageHeader } from '../components/PageHeader';
import { Button } from '../components/Button';
import { Modal } from '../components/Modal';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';

export default function ApiKeys() {
  const toast = useToast();
  const { t, format, lang } = useI18n();
  const zh = lang === 'zh';

  const { data: items = [], isLoading, error } = useQuery({
    queryKey: ['api-keys'],
    queryFn: () => apiData<ApiKeyListItem[]>(`${API_PREFIX}/admin/api-keys`),
    staleTime: 0,
  });

  // 创建弹窗
  const [createOpen, setCreateOpen] = useState(false);
  const [newKeyName, setNewKeyName] = useState('');
  const [scopes, setScopes] = useState<string[]>([]);
  const [permissions, setPermissions] = useState('read_only');
  const [newKeyExpiresAt, setNewKeyExpiresAt] = useState('');
  // 创建成功后显示完整 key
  const [createdKey, setCreatedKey] = useState<CreateApiKeyResponse | null>(null);

  // 编辑弹窗
  const [editOpen, setEditOpen] = useState(false);
  const [editingKeyId, setEditingKeyId] = useState<string | null>(null);
  const [editKeyName, setEditKeyName] = useState('');

  // 撤销确认
  const [revokeTarget, setRevokeTarget] = useState<ApiKeyListItem | null>(null);

  const createMutation = useMutation({
    mutationFn: (body: { name: string; permissions: string; expires_at?: string }) =>
      apiData<CreateApiKeyResponse>(`${API_PREFIX}/admin/api-keys`, {
        method: 'POST',
        body: JSON.stringify(body),
      }),
    onSuccess: (data) => {
      getQueryClient().invalidateQueries({ queryKey: ['api-keys'] });
      setCreatedKey(data);
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('saveFailed'), 'error');
    },
  });

  const updateMutation = useMutation({
    mutationFn: ({ id, name }: { id: string; name: string }) =>
      apiData(`${API_PREFIX}/admin/api-keys/${id}`, {
        method: 'PATCH',
        body: JSON.stringify({ name }),
      }),
    onSuccess: () => {
      getQueryClient().invalidateQueries({ queryKey: ['api-keys'] });
      closeEditDialog();
      toast(t('apiKeyUpdated'), 'success');
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('saveFailed'), 'error');
    },
  });

  const revokeMutation = useMutation({
    mutationFn: (id: string) =>
      apiData(`${API_PREFIX}/admin/api-keys/${id}`, { method: 'DELETE' }),
    onSuccess: () => {
      getQueryClient().invalidateQueries({ queryKey: ['api-keys'] });
      setRevokeTarget(null);
      toast(t('apiKeyRevoked'), 'success');
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('deleteFailed'), 'error');
      setRevokeTarget(null);
    },
  });

  function openCreate() {
    setNewKeyName('');
    setPermissions('read_only');
    setScopes([]);
    setNewKeyExpiresAt('');
    setCreatedKey(null);
    setCreateOpen(true);
  }

  function closeCreate() {
    if (createMutation.isPending) return;
    setCreateOpen(false);
    createMutation.reset();
    setCreatedKey(null);
  }

  function handleCreate() {
    if (!newKeyName.trim()) {
      toast(t('apiKeyNameRequired'), 'error');
      return;
    }
    if (newKeyExpiresAt && new Date(newKeyExpiresAt) <= new Date()) {
      toast(zh ? '请选择未来的过期时间' : 'Choose a future expiration date', 'error');
      return;
    }
    if (permissions === 'scoped' && !scopes.length) return toast(zh ? '至少选择一项权限' : 'Select a scope', 'error');
    createMutation.mutate({
      name: newKeyName.trim(),
      permissions: permissions === 'scoped' ? scopes.join(',') : permissions,
      expires_at: newKeyExpiresAt ? new Date(newKeyExpiresAt).toISOString() : undefined,
    });
  }

  function copyKeyToClipboard() {
    if (!createdKey?.api_key) return;
    if (!navigator.clipboard) return toast(t('copyFailed'), 'error');
    navigator.clipboard.writeText(createdKey.api_key).then(
      () => toast(t('copySuccess'), 'success'),
      () => toast(t('copyFailed'), 'error'),
    );
  }

  function openEdit(key: ApiKeyListItem) {
    setEditingKeyId(key.id);
    setEditKeyName(key.name);
    setEditOpen(true);
  }

  function closeEditDialog() {
    setEditOpen(false);
    setEditingKeyId(null);
    setEditKeyName('');
  }

  function handleSaveEdit() {
    if (!editKeyName.trim() || !editingKeyId) return;
    updateMutation.mutate({ id: editingKeyId, name: editKeyName.trim() });
  }

  function confirmRevoke() {
    if (!revokeTarget) return;
    revokeMutation.mutate(revokeTarget.id);
  }

  const date = (value: string) => new Date(value.replace(/^(\d{4}-\d\d-\d\d) (\d\d:\d\d:\d\d)$/, '$1T$2Z')).toLocaleString(zh ? 'zh-CN' : 'en-US', {dateStyle:'medium', timeStyle:'short'});
  return (
    <>
      <PageHeader title={t('apiKeysTitle')} subtitle={format('apiKeysCount', { count: items.length })}
        actions={<Button onClick={openCreate}><Plus size={17} />{t('newApiKey')}</Button>} />
      <div className="integration-list">
        {error ? <p role="alert">{error.message}</p> : isLoading ? t('loading') : !items.length && <p className="integration-note">{t('noApiKeys')}</p>}
        {items.map(key => {
          const expired = key.expires_at && new Date(key.expires_at) <= new Date();
          return <article className="integration-row" key={key.id}>
            <div className="integration-mark"><KeyRound /></div>
            <div className="integration-copy">
              <div className="integration-line">
                <h2>{key.name}</h2>
                <span className="integration-chip" data-tone={key.permissions === 'read_write' ? 'iris' : undefined} style={{whiteSpace:"normal",overflowWrap:"anywhere"}}>{key.permissions.split(",").join(", ")}</span>
                {expired && <span className="integration-chip" data-tone="error">{zh ? '已过期' : 'Expired'}</span>}
              </div>
              <p><code>{key.key_prefix}••••••••</code></p>
              <div className="integration-line integration-note">
                <span>{t('apiKeyCreated')} · {date(key.created_at)}</span>
                <span>{t('apiKeyLastUsed')} · {key.last_used_at ? date(key.last_used_at) : t('apiKeyNeverUsed')}</span>
                <span>{t('apiKeyExpires')} · {key.expires_at ? date(key.expires_at) : t('apiKeyNoExpiry')}</span>
              </div>
            </div>
            <div className="integration-actions">
              <button className="collection-quiet" onClick={() => openEdit(key)}><Pencil size={15}/>{t('edit')}</button>
              <button className="collection-quiet integration-chip" data-tone="error" disabled={revokeMutation.isPending} onClick={() => setRevokeTarget(key)}>{t('revoke')}</button>
            </div>
          </article>;
        })}
      </div>
      <Modal open={createOpen} onClose={closeCreate} title={t('createApiKeyTitle')}
        actions={createdKey ? <Button onClick={closeCreate}>{t('close')}</Button> : <>
          <Button variant="ghost" disabled={createMutation.isPending} onClick={closeCreate}>{t('cancel')}</Button>
          <Button form="create-key" type="submit" disabled={!newKeyName.trim()} loading={createMutation.isPending}>{t('create')}</Button>
        </>}>
        {createdKey ? <div className="integration-form">
          <p className="integration-error">{t('apiKeyShowOnceWarning')}</p>
          <label>{createdKey.name}<textarea readOnly rows={3} value={createdKey.api_key} onFocus={e => e.currentTarget.select()} /></label>
          <div className="integration-line">
            <Button variant="ghost" onClick={copyKeyToClipboard}><Copy size={16}/>{zh ? '复制密钥' : 'Copy key'}</Button>
            <small>{createdKey.expires_at ? date(createdKey.expires_at) : t('apiKeyNoExpiry')}</small>
          </div>
        </div> : <form id="create-key" className="integration-form" onSubmit={e => {e.preventDefault(); if (!createMutation.isPending) handleCreate();}}>
          <label>{t('apiKeyName')}<input required value={newKeyName} onChange={e => setNewKeyName(e.target.value)} placeholder={t('apiKeyNamePlaceholder')} /></label>
          <label>{t('permissionLabel')}<select value={permissions} onChange={e => setPermissions(e.target.value)}>
            <option value="read_only">{t('readOnly')} (read_only)</option>
            <option value="read_write">{t('readWrite')} (read_write)</option>
            <option value="scoped">{zh ? '自定义权限' : 'Custom scopes'}</option>
          </select></label>
          {permissions === 'scoped' && <fieldset className="key-scopes">
            <legend>{zh ? '自定义权限' : 'Custom scopes'}</legend>
            {Object.entries(scopeLabels).map(([scope, labels]) => (
              <label key={scope}>
                <input type="checkbox" checked={scopes.includes(scope)}
                  onChange={e => setScopes(e.target.checked ? [...scopes, scope] : scopes.filter(x => x !== scope))} />
                <span>
                  <strong>{labels[lang].title}</strong>
                  <code>{scope}</code>
                  <small>{labels[lang].description}</small>
                </span>
              </label>
            ))}
          </fieldset>}
          <label>{t('apiKeyExpires')}<input type="datetime-local" value={newKeyExpiresAt} onChange={e => setNewKeyExpiresAt(e.target.value)} />
            <small>{zh ? '按本地时间设置，留空表示永不过期。' : 'Local time. Leave empty for no expiration.'}</small></label>
        </form>}
      </Modal>
      <Modal open={editOpen} onClose={closeEditDialog} title={t('editApiKeyTitle')}
        actions={<>
          <Button variant="ghost" onClick={closeEditDialog} disabled={updateMutation.isPending}>{t('cancel')}</Button>
          <Button type="submit" form="edit-key" disabled={!editKeyName.trim()} loading={updateMutation.isPending}>{t('save')}</Button>
        </>}>
        <form className="integration-form" id="edit-key" onSubmit={e => {e.preventDefault(); if (!updateMutation.isPending) handleSaveEdit();}}>
          <label>{t('apiKeyName')}<input required value={editKeyName} onChange={e => setEditKeyName(e.target.value)} /></label>
        </form>
      </Modal>

      {/* 撤销确认 */}
      <ConfirmDialog
        open={!!revokeTarget}
        onClose={() => setRevokeTarget(null)}
        onConfirm={confirmRevoke}
        title={t('revokeApiKeyTitle')}
        message={format('revokeApiKeyMessage', { name: revokeTarget?.name || '' })}
        variant="danger"
        confirmText={t('revoke')}
      />
    </>
  );
}
