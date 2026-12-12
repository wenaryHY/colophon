import { useState } from 'react';
import { Puzzle, RefreshCw } from 'lucide-react';
import { Modal } from '../components/Modal';
import { SettingsDialog } from './PluginSettings';
import { useSlots } from '../lib/slots';
import { useQuery, useMutation } from '@tanstack/react-query';
import { apiData, API_PREFIX, getQueryClient } from '../lib/api';
import { PageHeader } from '../components/PageHeader';
import { Button } from '../components/Button';
import { useI18n } from '../i18n';
import { useToast } from '../contexts/ToastContext';

interface PluginInfo {
  id: string;
  title: string;
  version: string;
  description?: string;
  author?: string;
  enabled: boolean;
  has_settings: boolean;
  has_admin: boolean;
}

export default function PluginManager() {
  const toast = useToast();
  const { t, lang } = useI18n();
  const zh = lang === 'zh';
  const { slots } = useSlots();
  const [help, setHelp] = useState(false);
  const [selected, select] = useState('');
  const query = useQuery({
    queryKey: ['plugins'],
    queryFn: () => apiData<{ plugins: PluginInfo[] }>(API_PREFIX + '/admin/plugins'),
  });
  const refresh = () => getQueryClient().invalidateQueries({ queryKey: ['plugins'] });
  const toggle = useMutation({
    mutationFn: (id: string) => apiData<{enabled: boolean}>(API_PREFIX + '/admin/plugins/' + encodeURIComponent(id) + '/toggle', { method: 'POST' }),
    onSuccess: async ({enabled}, id) => {
      getQueryClient().invalidateQueries({queryKey: ['pluginSettings', id]});
      await refresh();
      toast(enabled ? (zh ? '插件已启用' : 'Plugin enabled') : (zh ? '插件已停用' : 'Plugin disabled'), 'success');
    },
    onError: error => toast(error.message, 'error'),
  });
  const plugins = query.data?.plugins ?? [];
  const count = plugins.filter(p => p.enabled).length;
  return <section>
    <PageHeader title={zh ? '插件管理' : 'Plugins'} subtitle={zh ? '管理本地 Wasm 扩展、后台插槽和运行参数。' : 'Manage local Wasm extensions, admin slots and settings.'}
      actions={<><Button variant="ghost" disabled={query.isFetching} onClick={refresh}><RefreshCw size={16}/>{zh ? '刷新列表' : 'Refresh'}</Button>
        <Button onClick={() => setHelp(true)}>{zh ? '安装指南' : 'Installation guide'}</Button></>} />
    <div className="integration-list">
      {query.isLoading ? t('loading') : query.isError ? <p role="alert">{query.error.message}</p> : <>
        <p className="integration-note">{zh ? `已安装 ${plugins.length} 个插件 · 已启用 ${count} 个 · 已停用 ${plugins.length - count} 个` : `${plugins.length} installed · ${count} enabled · ${plugins.length - count} disabled`}</p>
        {!plugins.length && <p className="integration-note">{zh ? '暂无插件，打开安装指南了解如何添加。' : 'No plugins yet. Open the installation guide to get started.'}</p>}
        {plugins.map(p => <article key={p.id} className="integration-row">
          <div className="integration-mark" data-tone="iris"><Puzzle /></div>
          <div className="integration-copy">
            <div className="integration-line"><h2>{p.title}</h2><span className="integration-chip" data-tone="iris">Wasm</span><code>v{p.version}</code></div>
            <p>{p.description}</p>
            <div className="integration-line"><code>{p.id}</code><small>{p.author}</small>
              {p.enabled && slots.filter(s => s.plugin_name === p.id).map(s => <span key={s.target + s.entry} className="integration-chip">{s.target} · {s.label}</span>)}
            </div>
          </div>
          <div className="integration-actions">
            {p.has_settings && <Button variant="ghost" disabled={!p.enabled || toggle.isPending} onClick={() => select(p.id)}>{zh ? '配置参数' : 'Configure'}</Button>}
            <button className="integration-switch" role="switch" aria-label={p.title} aria-checked={p.enabled} disabled={toggle.isPending} onClick={() => toggle.mutate(p.id)} />
          </div>
        </article>)}
      </>}
    </div>
    <Modal title={zh ? '安装指南' : 'Installation guide'} open={help} onClose={() => setHelp(false)}>
      <div className="integration-form">
        <p>{zh ? '将可信插件放在服务端插件目录中，目录名与插件 ID 保持一致。默认路径如下。' : 'Place trusted plugins in the server plugin directory using their ID as the folder name. Default paths are shown below.'}</p>
        <code>plugins/&lt;id&gt;/plugin.toml<br/>plugins/&lt;id&gt;/plugin.wasm</code>
        <p>{zh ? '重启 Colophon 后刷新列表，再打开开关启用插件。刷新列表只会读取已加载的插件。' : 'Restart Colophon, refresh this list and enable the plugin. Refresh only lists loaded plugins.'}</p>
      </div>
    </Modal>
    {selected && <SettingsDialog name={selected} close={() => select('')} />}
  </section>;
}
