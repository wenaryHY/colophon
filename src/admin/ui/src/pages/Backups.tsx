import { useRef, useState } from 'react';
import { useQuery, useMutation } from '@tanstack/react-query';
import {
  API,
  API_PREFIX,
  createBackup,
  deleteBackup as deleteBackupApi,
  listBackups,
  mergeRestoreBackup,
  getBackupSchedule,
  updateBackupSchedule,
} from '../lib/api';
import { getQueryClient } from '../lib/api';
import { PageHeader } from '../components/PageHeader';
import { Button } from '../components/Button';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';
import { Archive, Download, Trash2 } from 'lucide-react';
import { ConfirmDialog } from '../components/ConfirmDialog';
import './integrations.css';
import './backup.css';

function formatBytes(size: number): string {
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / (1024 * 1024)).toFixed(2)} MB`;
}

function formatDateTime(iso: string | null | undefined): string {
  if (!iso) return '—';
  try {
    return new Date(iso.includes('T') ? iso : iso.replace(' ', 'T') + 'Z').toLocaleString();
  } catch {
    return iso;
  }
}

// ── 页面组件 ──

export default function Backups() {
  const toast = useToast();
  const { t, format, lang } = useI18n();
  const zh = lang === 'zh';
  const restoreInputRef = useRef<HTMLInputElement>(null);
  const [downloadingBackupId, setDownloadingBackupId] = useState<string | null>(null);
  const [mergeRestoringId, setMergeRestoringId] = useState<string | null>(null);

  // ── 定时备份计划 ──
  const [scheduleEnabled, setScheduleEnabled] = useState(false);
  const [scheduleFrequency, setScheduleFrequency] = useState('daily');
  const [scheduleHour, setScheduleHour] = useState(3);
  const [scheduleMinute, setScheduleMinute] = useState(0);
  const [scheduleProvider, setScheduleProvider] = useState('local');
  const scheduleInitRef = useRef(false);

  const {
    data: scheduleData,
    isLoading: scheduleLoading, error: scheduleError,
  } = useQuery({
    queryKey: ['backup-schedule'],
    queryFn: () => getBackupSchedule(),
    staleTime: 30_000,
  });

  // 从接口数据初始化表单
  if (scheduleData && !scheduleInitRef.current) {
    setScheduleEnabled(scheduleData.enabled);
    setScheduleFrequency(scheduleData.frequency || 'daily');
    setScheduleHour(scheduleData.hour ?? 3);
    setScheduleMinute(scheduleData.minute ?? 0);
    setScheduleProvider(scheduleData.provider || 'local');
    scheduleInitRef.current = true;
  }

  const saveScheduleMutation = useMutation({
    mutationFn: () =>
      updateBackupSchedule({
        enabled: scheduleEnabled,
        frequency: scheduleFrequency,
        hour: scheduleHour,
        minute: scheduleMinute,
        provider: scheduleProvider,
      }),
    onSuccess: () => {
      toast(t('scheduleSaved'), 'success');
      getQueryClient().invalidateQueries({ queryKey: ['backup-schedule'] });
    },
    onError: (error) =>
      toast(error instanceof Error ? error.message : t('scheduleSaveFailed'), 'error'),
  });

  // ── 备份历史 ──
  const { data: backups = [], error, isLoading, isFetching, refetch: refetchBackups } = useQuery({
    queryKey: ['backups'],
    queryFn: () => listBackups(),
    staleTime: 0,
    refetchInterval: q => q.state.data?.some(b => ['pending','running','in_progress'].includes(b.status)) ? 3000 : false,
  });

  async function downloadBackupById(backupId: string) {
    try {
      setDownloadingBackupId(backupId);
      const res = await fetch(`${API}${API_PREFIX}/admin/backup/${backupId}`, {
        credentials: 'include',
      });
      if (!res.ok) {
        throw new Error(t('downloadBackupFailed'));
      }
      const blob = await res.blob();
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `colophon_backup_${backupId}_${new Date().toISOString().slice(0, 10)}.zip`;
      a.click();
      URL.revokeObjectURL(url);
      toast(t('backupDownloadStarted'), 'success');
    } catch (error) {
      toast(error instanceof Error ? error.message : t('downloadBackupFailed'), 'error');
    } finally {
      setDownloadingBackupId(null);
    }
  }

  const createBackupMutation = useMutation({
    mutationFn: () => createBackup('local'),
    onSuccess: () => { toast(t('backupCreated'), 'success'); refetchBackups(); },
    onError: (error) => toast(error instanceof Error ? error.message : t('createBackupFailed'), 'error'),
  });

  const mergeRestoreMutation = useMutation({
    mutationFn: (backupId: string) => mergeRestoreBackup(backupId),
    onSuccess: () => {
      toast(t('mergeRestoreSuccess'), 'success');
      setMergeRestoringId(null);
      setTimeout(() => location.reload(), 1200);
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('mergeRestoreFailed'), 'error');
      setMergeRestoringId(null);
    },
  });

  const deleteBackupMutation = useMutation({
    mutationFn: (backupId: string) => deleteBackupApi(backupId),
    onSuccess: () => { toast(t('backupDeleted'), 'success'); refetchBackups(); },
    onError: (error) => toast(error instanceof Error ? error.message : t('deleteBackupFailed'), 'error'),
  });

  const [pending, ask] = useState<{kind:'merge'|'delete'; id:string} | {kind:'import'; file:File} | null>(null);
  const upload = useMutation({
    mutationFn: async (file:File) => {
      const body = new FormData();
      body.append('file', file);
      const response = await fetch(API + API_PREFIX + '/admin/backup/restore', {method:'POST',body,credentials:'include'});
      const result = await response.json();
      if(!response.ok || result.code !== 0) throw Error(result.message || t('importFailed'));
    },
    onSuccess: () => { toast(t('backupImportSuccess'), 'success'); location.reload(); },
    onError: e => toast(e.message, 'error'),
  });
  const locked = createBackupMutation.isPending || upload.isPending || mergeRestoreMutation.isPending || deleteBackupMutation.isPending || !!downloadingBackupId || saveScheduleMutation.isPending;
  return <section>
    <PageHeader title={zh ? '备份管理' : 'Backups'} subtitle={t('manualBackupDesc')} actions={<>
      <input hidden type="file" ref={restoreInputRef} accept=".zip" onChange={e => {
        const file = e.currentTarget.files?.[0];
        e.currentTarget.value = '';
        if (file) ask({kind:'import', file});
      }}/>
      <Button variant="ghost" loading={upload.isPending} disabled={locked} onClick={() => restoreInputRef.current?.click()}>{t('importBackup')}</Button>
      <Button disabled={locked} loading={createBackupMutation.isPending} onClick={() => createBackupMutation.mutate()}>{t('createBackup')}</Button>
    </>} />
    <section className="backup-plan">
      <div className="integration-line">
        <div className="integration-copy"><h2>{t('scheduledBackup')}</h2><p>{t('scheduledBackupDesc')}</p></div>
        <button role="switch" className="integration-switch" aria-label={t('enableScheduledBackup')} aria-checked={scheduleEnabled} disabled={!scheduleData || locked} onClick={() => setScheduleEnabled(!scheduleEnabled)} />
      </div>
      {scheduleError ? <p role="alert">{scheduleError.message}</p> : scheduleLoading ? t('loading') :
        <fieldset className="integration-form" disabled={locked || !scheduleEnabled}>
          <label>{t('backupFrequency')}<select value={scheduleFrequency} onChange={e=>setScheduleFrequency(e.target.value)}>
            <option value="daily">{t('frequencyDaily')}</option><option value="hourly">{t('frequencyHourly')}</option>
          </select></label>
          <label>{t('backupTime')}<input type="time" disabled={scheduleFrequency === 'hourly'} value={[scheduleHour,scheduleMinute].map(n=>String(n).padStart(2,'0')).join(':')}
            onChange={e=>{if(e.target.value){const [h,m]=e.target.value.split(':').map(Number);setScheduleHour(h);setScheduleMinute(m);}}}/>
            {scheduleFrequency === 'hourly' && <small>{t('hourlyHint')}</small>}</label>
          <label>{t('backupStorage')}<select value={scheduleProvider} onChange={e=>setScheduleProvider(e.target.value)}>
            <option value="local">{t('providerLocal')}</option><option value="s3">{t('providerS3')}</option>
          </select></label>
        </fieldset>}
      <div className="integration-line">
        <div className="integration-copy"><p>{t('scheduleLastRun')} · {formatDateTime(scheduleData?.last_run_at)}<br/>
          {t('scheduleNextRun')} · {formatDateTime(scheduleData?.next_run_at)}</p></div>
        <Button variant="ghost" disabled={locked || !scheduleData} loading={saveScheduleMutation.isPending} onClick={()=>saveScheduleMutation.mutate()}>{t('saveSchedule')}</Button>
      </div>
    </section>
    <div className="integration-line">
      <h2>{t('backupHistory')} · {backups.length}</h2>
      <button className="collection-quiet" disabled={isFetching} onClick={()=>refetchBackups()}>{zh?'刷新':'Refresh'}</button>
    </div>
    {locked && <progress className="backup-progress" aria-label={t('loading')} />}
    {error ? <p role="alert">{error.message}</p> : isLoading ? t('loading') : !backups.length && <p className="integration-note">{t('noBackup')}</p>}
    {backups.map(b => <article className="integration-row" key={b.id}>
      <div className="integration-mark"><Archive /></div>
      <div className="integration-copy">
        <div className="integration-line"><h2>{formatDateTime(b.created_at)}</h2>
          <span className="integration-chip" data-tone={b.status === 'completed' ? 'success' : b.status === 'failed' ? 'error' : undefined}>{zh ? ({completed:'已完成',failed:'失败',pending:'等待中',running:'备份中',in_progress:'备份中'} as Record<string,string>)[b.status] ?? b.status : b.status}</span></div>
        <p>{b.provider === 'local' ? t('providerLocal') : b.provider} · {formatBytes(b.size)} · <code>{b.id.slice(0,8)}</code></p>
        {b.error_message && <p className="integration-error">{b.error_message}</p>}
      </div>
      <div className="integration-actions">
        <Button variant="ghost" disabled={locked || b.status !== 'completed'} loading={mergeRestoringId===b.id} onClick={()=>ask({kind:'merge',id:b.id})}>{zh?'合并恢复':'Merge restore'}</Button>
        <button className="collection-quiet" disabled={locked || b.status !== 'completed'} onClick={()=>downloadBackupById(b.id)}><Download size={16}/>{zh?'下载':'Download'}</button>
        <button className="collection-quiet" aria-label={t('delete')} disabled={locked} onClick={()=>ask({kind:'delete',id:b.id})}><Trash2 size={16}/></button>
      </div>
    </article>)}
    {pending && <ConfirmDialog open onClose={()=>ask(null)} onConfirm={()=>{
      if(pending.kind==='import') upload.mutate(pending.file);
      else if(pending.kind==='merge'){setMergeRestoringId(pending.id);mergeRestoreMutation.mutate(pending.id);}
      else deleteBackupMutation.mutate(pending.id);
    }} message={pending.kind==='import'?format('backupConfirm',{filename:pending.file.name}):
      t(pending.kind==='merge'?'mergeRestoreConfirm':'deleteBackupConfirm') + ' · ' + pending.id.slice(0,8)} />}
  </section>;
}
