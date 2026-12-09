import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Modal } from './Modal';
import { Button } from './Button';
import { ConfirmDialog } from './ConfirmDialog';
import { IconClock, IconRefreshCw } from './Icons';
import { useI18n } from '../i18n';
import { useToast } from '../contexts/ToastContext';
import { API_PREFIX, apiData, getRevision, listRevisions, restoreRevision } from '../lib/api';
import type { Revision, RevisionSummary, Setting } from '../types';

/** 保留上限的默认值，与后端 DEFAULT_MAX_REVISIONS 一致 */
const FALLBACK_MAX_REVISIONS = 10;

interface RevisionPanelProps {
  open: boolean;
  onClose: () => void;
  postId: string;
  /** 恢复成功后回调，用于把编辑器内容刷新为恢复后的内容 */
  onRestored?: () => void;
}

export function RevisionPanel({ open, onClose, postId, onRestored }: RevisionPanelProps) {
  const { t } = useI18n();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [confirmId, setConfirmId] = useState<string | null>(null);

  const listQuery = useQuery({
    queryKey: ['revisions', postId],
    queryFn: () => listRevisions(postId),
    enabled: open && !!postId,
  });

  const detailQuery = useQuery({
    queryKey: ['revision', postId, selectedId],
    queryFn: () => getRevision(postId, selectedId as string),
    enabled: !!selectedId,
  });

  const restoreMutation = useMutation({
    mutationFn: (revisionId: string) => restoreRevision(postId, revisionId),
    onSuccess: () => {
      toast(t('revisionRestored'), 'success');
      setSelectedId(null);
      setConfirmId(null);
      queryClient.invalidateQueries({ queryKey: ['revisions', postId] });
      queryClient.invalidateQueries({ queryKey: ['post', postId] });
      onRestored?.();
    },
    onError: () => {
      toast(t('revisionRestoreFailed'), 'error');
    },
  });

  const settingsQuery = useQuery({
    queryKey: ['settings'],
    queryFn: () => apiData<Setting[]>(`${API_PREFIX}/admin/settings`),
    enabled: open,
    staleTime: 60_000,
  });

  const revisions: RevisionSummary[] = listQuery.data ?? [];
  const selected: Revision | undefined = detailQuery.data;

  const maxRevisions = Number(
    settingsQuery.data?.find((item) => item.key === 'post_revision_max_count')?.value ??
      FALLBACK_MAX_REVISIONS
  );
  const limitText = Number.isFinite(maxRevisions) && maxRevisions > 0
    ? String(maxRevisions)
    : t('revisionUnlimited');

  function handleClose() {
    setSelectedId(null);
    setConfirmId(null);
    onClose();
  }

  return (
    <>
      <Modal
        open={open}
        onClose={handleClose}
        title={t('revisionHistory')}
        width="760px"
        actions={
          <Button variant="ghost" onClick={handleClose}>
            {t('close')}
          </Button>
        }
      >
        <p style={{ fontSize: '13px', color: 'var(--md-outline)', marginBottom: '16px' }}>
          {t('revisionHistoryDesc').replace('{count}', limitText)}
        </p>

        {listQuery.isLoading && (
          <p style={{ fontSize: '13px', color: 'var(--md-outline)' }}>{t('loading')}</p>
        )}

        {listQuery.isError && (
          <p style={{ fontSize: '13px', color: 'var(--danger-500)' }}>{t('revisionLoadFailed')}</p>
        )}

        {!listQuery.isLoading && revisions.length === 0 && (
          <div style={{ padding: '32px 0', textAlign: 'center' }}>
            <p style={{ fontSize: '14px', fontWeight: 600, color: 'var(--md-on-surface)' }}>
              {t('revisionEmpty')}
            </p>
            <p style={{ fontSize: '13px', color: 'var(--md-outline)', marginTop: '6px' }}>
              {t('revisionEmptyDesc')}
            </p>
          </div>
        )}

        {revisions.length > 0 && (
          <div style={{ display: 'flex', gap: '16px', alignItems: 'flex-start' }}>
            {/* 版本列表 */}
            <div style={{ width: '240px', flexShrink: 0, display: 'flex', flexDirection: 'column', gap: '8px' }}>
              {revisions.map((rev) => {
                const isActive = rev.id === selectedId;
                return (
                  <button
                    key={rev.id}
                    onClick={() => setSelectedId(rev.id)}
                    style={{
                      textAlign: 'left',
                      padding: '10px 12px',
                      borderRadius: 'var(--radius-md)',
                      border: `1px solid ${isActive ? 'var(--md-primary)' : 'var(--md-outline-variant)'}`,
                      background: isActive ? 'var(--md-primary-container)' : 'transparent',
                      cursor: 'pointer',
                      transition: 'all 0.15s ease',
                    }}
                  >
                    <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
                      <IconClock size={13} />
                      <span style={{ fontSize: '12px', fontWeight: 600, color: 'var(--md-on-surface)' }}>
                        {t('revisionVersion').replace('{number}', String(rev.revision_number))}
                      </span>
                    </div>
                    <div style={{ fontSize: '13px', color: 'var(--md-on-surface)', marginTop: '4px' }}>
                      {rev.title}
                    </div>
                    <div style={{ fontSize: '11px', color: 'var(--md-outline)', marginTop: '2px' }}>
                      {rev.created_at}
                    </div>
                  </button>
                );
              })}
            </div>

            {/* 预览区 */}
            <div style={{ flex: 1, minWidth: 0 }}>
              {!selectedId && (
                <p style={{ fontSize: '13px', color: 'var(--md-outline)' }}>
                  {t('revisionPreview')}
                </p>
              )}
              {selectedId && detailQuery.isLoading && (
                <p style={{ fontSize: '13px', color: 'var(--md-outline)' }}>{t('loading')}</p>
              )}
              {selected && (
                <div>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '12px' }}>
                    <span style={{ fontSize: '13px', fontWeight: 600 }}>{selected.title}</span>
                    <Button
                      variant="primary"
                      onClick={() => setConfirmId(selected.id)}
                      disabled={restoreMutation.isPending}
                    >
                      <IconRefreshCw size={14} />
                      {t('revisionRestore')}
                    </Button>
                  </div>
                  <pre
                    style={{
                      margin: 0,
                      padding: '12px',
                      borderRadius: 'var(--radius-md)',
                      background: 'var(--md-surface-container-low)',
                      fontSize: '12px',
                      lineHeight: 1.6,
                      color: 'var(--md-on-surface)',
                      whiteSpace: 'pre-wrap',
                      wordBreak: 'break-word',
                      maxHeight: '360px',
                      overflowY: 'auto',
                    }}
                  >
                    {selected.content_md}
                  </pre>
                </div>
              )}
            </div>
          </div>
        )}
      </Modal>

      <ConfirmDialog
        open={!!confirmId}
        onClose={() => setConfirmId(null)}
        onConfirm={() => confirmId && restoreMutation.mutate(confirmId)}
        title={t('revisionRestore')}
        message={t('revisionRestoreConfirm').replace('{title}', selected?.title ?? '')}
        confirmText={t('revisionRestore')}
        variant="warning"
      />
    </>
  );
}
