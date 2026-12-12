import { useEffect, useState } from 'react';
import { ArrowDown, ArrowUp, Eye, Pencil, Trash2 } from 'lucide-react';
import { PageHeader } from '../components/PageHeader';
import { Button } from '../components/Button';
import { Modal } from '../components/Modal';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';
import { loadFabConfig, saveFabConfig, DEFAULT_FAB_CONFIG, type FabAction } from '../fab/FabConfigStorage';
import './integrations.css';
import './fab-settings.css';

const flags = {enabled:'fabEnable', draggable:'fabDraggable',snapToEdge:'fabSnapToEdge',autoHide:'fabAutoHide'} as const;

export default function FabSettings() {
  const { t, lang } = useI18n();
  const zh = lang === 'zh';
  const toast = useToast();
  const [config, setConfig] = useState(loadFabConfig);
  const [expanded, expand] = useState(true);
  const [hidden, hide] = useState(() => localStorage.getItem('fab-hidden') === 'true');
  const [editor, edit] = useState<FabAction | null>(null);
  const [target, confirm] = useState<FabAction | 'reset' | null>(null);
  const actions = [...config.actions].sort((a,b) => a.order-b.order);

  useEffect(() => {
    const refresh = () => hide(localStorage.getItem('fab-hidden') === 'true');
    window.addEventListener('fab-visibility-change',refresh);
    return () => window.removeEventListener('fab-visibility-change',refresh);
  }, []);

  function replace(items: FabAction[]) {
    setConfig({...config, actions:items.map((a,order)=>({...a,order}))});
  }
  function move(index:number, by:number) {
    const next = actions.slice();
    next.splice(index+by,0,...next.splice(index,1));
    replace(next);
  }
  function save(next = config) {
    if (!saveFabConfig(next)) return toast(t('saveFailed'),'error');
    setConfig(next);
    toast(zh?'浮动按钮设置已保存':'Button settings saved','success');
  }
  function submit() {
    if (!editor || !editor.label.trim() || !editor.icon.trim()) return;
    if (editor.action && !editor.action.value.trim()) return;
    if (editor.action?.type === 'url') {
      try {
        const parsed = new URL(editor.action.value, location.origin);
        if (!['http:', 'https:'].includes(parsed.protocol)) throw Error();
      } catch { toast(zh?'请填写有效的 HTTP(S) 地址或站内路径':'Enter an HTTP(S) URL or local path','error'); return; }
    }
    const item = {...editor, label:editor.label.trim(),icon:editor.icon.trim()};
    replace(actions.some(a=>a.id===editor.id) ? actions.map(a=>a.id===editor.id?item:a) : [...actions,item]);
    edit(null);
  }
  return <section>
    <PageHeader title={t('fabSettingsTitle')} subtitle={zh?'管理后台的快捷操作，仅保存在当前浏览器。':'Admin shortcuts are saved in this browser.'}
      actions={<><Button variant="ghost" onClick={()=>confirm('reset')}>{t('resetDefault')}</Button>
        <Button onClick={()=>save()}>{t('save')}</Button></>} />
    {hidden && <Button variant="ghost" onClick={()=>{
      localStorage.removeItem('fab-hidden');
      window.dispatchEvent(new Event('fab-visibility-change'));
    }}>{zh?'重新显示浮动按钮':'Show floating button'}</Button>}
    <div className="fab-options">
      <div>
        <h2>{t('fabBasicSettings')}</h2>
        {(Object.keys(flags) as (keyof typeof flags)[]).map(key=>
          <div className="fab-option" key={key}>
            {t(flags[key])}
            <button className="integration-switch" role="switch" aria-label={t(flags[key])} aria-checked={config[key]}
              onClick={()=>setConfig({...config,[key]:!config[key]})} />
          </div>)}
      </div>
      <div className="fab-sample">
        <strong>{zh?'浮动按钮预览':'Button preview'}</strong>
        {!config.enabled ? <span>{zh?'已停用':'Disabled'}</span> : <>
          {expanded && actions.filter(a=>a.enabled).map(a=><span key={a.id}>{a.icon} {a.label}</span>)}
          <button aria-label={zh?'展开或收起预览':'Toggle sample'} aria-expanded={expanded} onClick={()=>expand(!expanded)}><Eye/></button>
        </>}
      </div>
    </div>
    <div className="integration-line"><h2>{t('fabActions')} · {actions.length}</h2>
      <Button variant="ghost" onClick={()=>edit({type:'custom',id:'action-'+Date.now(),label:'',icon:'⚙️',enabled:true,order:actions.length,action:{type:'url',value:''}})}>{t('addAction')}</Button>
    </div>
    {actions.map((a,index)=><article className="integration-row" key={a.id}>
      <div className="integration-mark">{a.icon}</div>
      <div className="integration-copy"><h2>{a.label}</h2><code>{a.action?.type ?? 'preview'}</code></div>
      <div className="integration-actions">
        <button className="collection-quiet" aria-label={zh?'上移':'Move up'} disabled={!index} onClick={()=>move(index,-1)}><ArrowUp size={16}/></button>
        <button className="collection-quiet" aria-label={zh?'下移':'Move down'} disabled={index===actions.length-1} onClick={()=>move(index,1)}><ArrowDown size={16}/></button>
        <button className="collection-quiet" aria-label={t('editAction')} onClick={()=>edit(a)}><Pencil size={16}/></button>
        {a.type==='custom' && <button className="collection-quiet" aria-label={t('deleteAction')} onClick={()=>confirm(a)}><Trash2 size={16}/></button>}
      </div>
    </article>)}
    {target && <ConfirmDialog open onClose={()=>confirm(null)}
      message={target==='reset'? t('resetDefault')+'?' : t('deleteAction')+' · '+target.label}
      onConfirm={()=>target==='reset'?save(DEFAULT_FAB_CONFIG):replace(actions.filter(a=>a.id!==target.id))}/>}
    {editor && <Modal open onClose={()=>edit(null)} title={actions.some(a=>a.id===editor.id)?t('editAction'):t('addAction')}
      actions={<><Button variant="ghost" onClick={()=>edit(null)}>{t('cancel')}</Button>
        <Button type="submit" form="fab-action" disabled={!editor.label.trim() || !editor.icon.trim() || (editor.type==='custom' && !editor.action?.value.trim())}>{zh?'应用':'Apply'}</Button></>}>
      <form className="integration-form" id="fab-action" onSubmit={e=>{e.preventDefault();submit();}}>
        <label>{t('fabActionName')}<input required value={editor.label} onChange={e=>edit({...editor,label:e.target.value})}/></label>
        <label>{t('fabActionIcon')}<input required maxLength={16} value={editor.icon} onChange={e=>edit({...editor,icon:e.target.value})}/></label>
        {editor.action && <>
          <label>{t('fabActionType')}<select value={editor.action.type} onChange={e=>edit({...editor,action:{type:e.target.value as 'url'|'event'|'script',value:''}})}>
            <option value="url">{t('fabActionTypeUrl')}</option><option value="event">{t('fabActionTypeEvent')}</option>
            <option value="script">{zh?'脚本（仅保存）':'Script (storage only)'}</option>
          </select></label>
          <label>{t('fabActionValue')}<input required value={editor.action.value} onChange={e=>edit({...editor,action:{type:editor.action!.type,value:e.target.value}})}/></label>
        </>}
      </form>
    </Modal>}
  </section>;
}
