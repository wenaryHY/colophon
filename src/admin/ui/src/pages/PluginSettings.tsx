import { useState } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { useQuery, useMutation } from '@tanstack/react-query';
import { apiData, API_PREFIX, getQueryClient } from '../lib/api';
import { useI18n } from '../i18n';
import { useToast } from '../contexts/ToastContext';
import { Button } from '../components/Button';
import { Modal } from '../components/Modal';
import './integrations.css';

interface SettingDef {
  key: string;
  label: string;
  type?: string;
  setting_type?: string;
  default?: string;
  description?: string;
  options?: { value: string; label: string }[];
}

export function SettingsDialog({name, close}: {name: string; close: () => void}) {
  const {lang, t} = useI18n();
  const zh = lang === 'zh';
  const toast = useToast();
  const [dirty, setDirty] = useState<Record<string, string>>({});
  const path = API_PREFIX + '/admin/plugins/' + encodeURIComponent(name) + '/settings';
  const queryKey = ['pluginSettings', name];
  const query = useQuery({
    queryKey, staleTime: 0,
    queryFn: () => apiData<{settings: SettingDef[]; values: Record<string, string>}>(path),
  });
  const fields = query.data?.settings ?? [];
  const values = Object.fromEntries(fields.map(s => [s.key, dirty[s.key] ?? query.data?.values[s.key] ?? s.default ?? s.options?.[0]?.value ?? '']));
  const save = useMutation({
    mutationFn: async () => {
      const result = await apiData<{updated:boolean}>(path, {method:'PUT', body: JSON.stringify({settings: values})});
      if (!result.updated) throw Error(zh ? '未保存，请检查插件是否启用。' : 'Not saved. Check whether the plugin is enabled.');
    },
    onSuccess: () => {
      getQueryClient().invalidateQueries({queryKey});
      toast(zh ? '插件参数已保存' : 'Settings saved', 'success');
      close();
    },
  });
  return <Modal open title={zh ? '配置参数' : 'Configure plugin'} onClose={() => { if (!save.isPending) close(); }}
    actions={<><Button variant="ghost" disabled={save.isPending} onClick={close}>{t('cancel')}</Button>
      <Button type="submit" form="plugin-settings" disabled={!fields.length || query.isError} loading={save.isPending}>{t('save')}</Button></>}>
    <form id="plugin-settings" className="integration-form" onSubmit={e => { e.preventDefault(); if (!save.isPending) save.mutate(); }}>
      <code>{name}</code>
      {query.isLoading ? t('loading') : query.isError ? <p role="alert">{query.error.message}</p> : !fields.length && (zh ? '请先启用插件，或检查插件是否支持配置。' : 'Enable the plugin first or check for available settings.')}
      {fields.map(s => {
        const kind = s.type ?? s.setting_type;
        const value = values[s.key];
        const update = (v:string) => setDirty(prev => ({...prev, [s.key]: v}));
        const props = {value, disabled: save.isPending};
        return <label key={s.key}>{s.label}
          {kind === 'bool' ? <input type="checkbox" checked={value === 'true'} disabled={save.isPending} onChange={e => update(String(e.target.checked))} />
            : kind === 'select' && s.options?.length ? <select {...props} onChange={e => update(e.target.value)}>{s.options.map(o => <option key={o.value} value={o.value}>{o.label}</option>)}</select>
            : kind === 'textarea' ? <textarea {...props} rows={4} onChange={e => update(e.target.value)} />
            : <input {...props} type={kind === 'number' ? 'number' : 'text'} onChange={e => update(e.target.value)} />}
          <small>{s.description}</small>
        </label>;
      })}
      {save.error && <p role="alert" className="integration-error">{save.error.message}</p>}
    </form>
  </Modal>;
}

export default function PluginSettings() {
  const {name} = useParams();
  const navigate = useNavigate();
  return name && <SettingsDialog key={name} name={name} close={() => navigate('/plugins')} />;
}
