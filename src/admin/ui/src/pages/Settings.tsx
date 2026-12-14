import { ConfirmDialog } from '../components/ConfirmDialog';
import { uploadFormats } from '../hooks/useUploadLimit';
import { useState } from 'react';
import { useQuery, useMutation } from '@tanstack/react-query';
import {
  apiData,
  API_PREFIX,
} from '../lib/api';
import { getQueryClient } from '../lib/api';
import { SlotRenderer } from '../components/SlotRenderer';
import type { Setting, ThemeSummary } from '../types';
import { PageHeader } from '../components/PageHeader';
import { Button } from '../components/Button';
import { Input } from '../components/Input';
import { Select, SelectItem } from '../components/Select';
import { TimePicker } from '../components/TimePicker';
import { NumberWheelPicker } from '../components/NumberWheelPicker';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';
import { useAuth } from '../contexts/AuthContext';
import './preferences.css';

function FormRow({label, hint, children}: {label:string; hint?:string; children:React.ReactNode}) {
  return <div className="pref-field" role="group" aria-label={label}>
    <span>{label}</span>{children}{hint && <small>{hint}</small>}
  </div>;
}

const groups = ['basicInfo','commentsAndReg','mediaSettings','contentRevisions','themeAppearance','trashCleanup','uiSettings'] as const;
type Group = typeof groups[number];
export default function Settings() {
  const toast = useToast();
  const { t, lang, setLang } = useI18n();
  const { user, refreshUser } = useAuth();
  const [group, setGroup] = useState<Group>('basicInfo');
  const [changes, setChanges] = useState<Record<string,string>>({});
  const { data: themes = [] } = useQuery({
    queryKey: ['settings-themes'],
    queryFn: () => apiData<ThemeSummary[]>(API_PREFIX+'/admin/themes'), staleTime: 0,
  });
  const { data: settings = [], isLoading, error } = useQuery({
    queryKey: ['settings'],
    queryFn: () => apiData<Setting[]>(API_PREFIX+'/admin/settings'), staleTime: 0,
  });
  const original = Object.fromEntries(settings.map(({key,value}) => [key,value]));
  const current = themes.find(theme => theme.active);
  if (current) original.active_theme = current.manifest.slug;
  const kv = {...original, ...changes};
  const [confirmAll, setConfirmAll] = useState(false);
  const allowAll = kv.media_allow_all === 'true';
  const allowed = new Set((kv.media_allowed_types ?? '').split(',').filter(Boolean));
  const invalidLimit = 'max_upload_size_mb' in changes &&
    (!/^\d+$/.test(changes.max_upload_size_mb) || Number(changes.max_upload_size_mb) < 1 || Number(changes.max_upload_size_mb) > 256);
  const dirty = Object.keys(changes).length > 0;
  function update(key:string,value:string) {
    setChanges(prev => {
      const next = {...prev,[key]:value};
      if(original[key] === value) delete next[key];
      return next;
    });
  }
  const saveSettingsMutation = useMutation({
    mutationFn: async () => {
      const {active_theme, ...payload} = changes;
      if(Object.keys(payload).length) {
        await apiData(API_PREFIX+'/admin/settings/batch', {method:'PATCH',body:JSON.stringify({settings:payload})});
      }
      if(active_theme) await apiData(API_PREFIX+'/admin/themes/'+encodeURIComponent(active_theme)+'/activate',{method:'POST'});
    },
    retry:0,
    onSuccess: async () => {
      await getQueryClient().invalidateQueries();
      setChanges({});
      toast(t('settingsSaved'),'success');
    },
    onError: e => toast(e.message,'error'),
  });

  const languageMutation = useMutation({
    mutationFn: async (newLang: 'zh' | 'en') => {
      setLang(newLang);
      if (user) {
        await apiData(`${API_PREFIX}/me/profile`, {
          method: 'PATCH',
          body: JSON.stringify({ language: newLang }),
        });
        await refreshUser();
      }
    },
    onError: (error) => toast(error instanceof Error ? error.message : t('languageSaveFailed'), 'error'),
  });

  const activeThemeOptions = themes.map((t) => ({ value: t.manifest.slug, label: t.manifest.name }));

  const zh = lang === 'zh';
  const busy = saveSettingsMutation.isPending;
  return (
    <>
      <PageHeader title={zh ? '站点设置' : 'Site settings'} subtitle={dirty ? (zh ? '有未保存的修改' : 'Unsaved changes') : t('basicInfoDesc')}
        actions={<>
          {dirty && <Button variant="ghost" disabled={busy} onClick={()=>setChanges({})}>{zh?'撤销更改':'Discard changes'}</Button>}
          <Button disabled={!dirty || busy || invalidLimit} onClick={()=>saveSettingsMutation.mutate()} loading={busy}>{t('saveChanges')}</Button>
        </>} />
      {error ? <p role="alert">{error.message}</p> : isLoading ? t('loading') :
      <div className="pref-shell">
        <div className="pref-nav">{groups.map(key=><button key={key} aria-pressed={group===key} onClick={()=>setGroup(key)}>{t(key)}</button>)}</div>
        <fieldset className="pref-group" disabled={busy}>
          <h2>{t(group)}</h2><p>{t(group+'Desc')}</p>
      {group === 'basicInfo' && <>
        <FormRow label={t('siteTitle')}>
          <Input value={kv.site_title || ''} onChange={(e) => update('site_title', e.target.value)} placeholder="Colophon" />
        </FormRow>
        <FormRow label={t('siteDescription')} hint={t('siteDescHint')}>
          <Input value={kv.site_description || ''} onChange={(e) => update('site_description', e.target.value)} placeholder="A personal blog powered by Colophon" />
        </FormRow>
        <FormRow label={t('siteUrl')} hint={t('siteUrlHintFull')}>
          <Input value={kv.site_url || ''} onChange={(e) => update('site_url', e.target.value)} placeholder="https://example.com" />
        </FormRow>
        <FormRow label={t('siteTimezone')} hint={t('siteTimezoneHint')}>
          <Select value={kv.site_timezone || 'UTC'} onChange={(e) => update('site_timezone', e.target.value)}>
            <SelectItem value="UTC">UTC</SelectItem>
            <SelectItem value="Asia/Shanghai">Asia/Shanghai (UTC+8)</SelectItem>
            <SelectItem value="Asia/Tokyo">Asia/Tokyo (UTC+9)</SelectItem>
            <SelectItem value="Asia/Seoul">Asia/Seoul (UTC+9)</SelectItem>
            <SelectItem value="Asia/Singapore">Asia/Singapore (UTC+8)</SelectItem>
            <SelectItem value="Asia/Kolkata">Asia/Kolkata (UTC+5:30)</SelectItem>
            <SelectItem value="Asia/Dubai">Asia/Dubai (UTC+4)</SelectItem>
            <SelectItem value="Europe/London">Europe/London (UTC+0)</SelectItem>
            <SelectItem value="Europe/Paris">Europe/Paris (UTC+1/+2)</SelectItem>
            <SelectItem value="Europe/Berlin">Europe/Berlin (UTC+1/+2)</SelectItem>
            <SelectItem value="Europe/Moscow">Europe/Moscow (UTC+3)</SelectItem>
            <SelectItem value="America/New_York">America/New_York (UTC-5/-4)</SelectItem>
            <SelectItem value="America/Chicago">America/Chicago (UTC-6/-5)</SelectItem>
            <SelectItem value="America/Denver">America/Denver (UTC-7/-6)</SelectItem>
            <SelectItem value="America/Los_Angeles">America/Los_Angeles (UTC-8/-7)</SelectItem>
            <SelectItem value="America/Sao_Paulo">America/Sao_Paulo (UTC-3)</SelectItem>
            <SelectItem value="Australia/Sydney">Australia/Sydney (UTC+10/+11)</SelectItem>
            <SelectItem value="Pacific/Auckland">Pacific/Auckland (UTC+12/+13)</SelectItem>
          </Select>
        </FormRow>
        <FormRow label={t('adminUrlLabel')} hint={t('adminUrlHint')}>
          <Input value={kv.site_url ? kv.site_url.replace(/\/$/, "") + "/admin" : kv.admin_url || ""} disabled placeholder="https://example.com/admin" />
        </FormRow>
      </>}

      {group === 'commentsAndReg' && <>
        <div className="pref-grid">
          <div style={{ display: 'flex', flexDirection: 'column' as const, gap: '18px' }}>
            <FormRow label={t('allowRegister')}>
              <Select value={kv.allow_register || 'true'} onChange={(e) => update('allow_register', e.target.value)}>
                <SelectItem value="true">{t('allowRegisterOption1')}</SelectItem><SelectItem value="false">{t('allowRegisterOption2')}</SelectItem>
              </Select>
            </FormRow>
            <FormRow label={t('allowComment')}>
              <Select value={kv.allow_comment || 'true'} onChange={(e) => update('allow_comment', e.target.value)}>
                <SelectItem value="true">{t('allowCommentOption1')}</SelectItem><SelectItem value="false">{t('allowCommentOption2')}</SelectItem>
              </Select>
            </FormRow>
          </div>
          <div style={{ display: 'flex', flexDirection: 'column' as const, gap: '18px' }}>
            <FormRow label={t('commentRequireLogin')}>
              <Select value={kv.comment_require_login || 'true'} onChange={(e) => update('comment_require_login', e.target.value)}>
                <SelectItem value="true">{t('requireLoginOption1')}</SelectItem><SelectItem value="false">{t('requireLoginOption2')}</SelectItem>
              </Select>
            </FormRow>
            <FormRow label={t('moderationMode')}>
              <Select value={kv.comment_moderation_mode || 'all'} onChange={(e) => update('comment_moderation_mode', e.target.value)}>
                <SelectItem value="all">{t('moderationAll')}</SelectItem><SelectItem value="first_comment">{t('moderationFirst')}</SelectItem><SelectItem value="none">{t('moderationNone')}</SelectItem>
              </Select>
            </FormRow>
          </div>
        </div>
        <FormRow label={t('commentMaxLength')} hint={t('maxLengthHint')}>
          <Input type="number" value={kv.comment_max_length || '2000'} onChange={(e) => update('comment_max_length', e.target.value)} />
        </FormRow>
      </>}

      {group === 'mediaSettings' && <>
        <FormRow label={t('maxMediaSize')} hint={t('maxMediaHint')}>
          <Input type="number" min={1} max={256} aria-invalid={invalidLimit} value={kv.max_upload_size_mb ?? ''}
            onChange={e => update('max_upload_size_mb', e.target.value)} />
        </FormRow>
        <FormRow label={t('allowedTypes')} hint={t('allowedTypesHint')}>
          <div className="pref-formats">
            {uploadFormats.map(ext => <label key={ext}>
              <input type="checkbox" disabled={allowAll} checked={allowAll || allowed.has(ext)}
                onChange={e => {
                  const next = new Set(allowed);
                  if (e.target.checked) next.add(ext);
                  else next.delete(ext);
                  update('media_allowed_types', Array.from(next).join(','));
                }} />
              {ext === 'jpeg' ? 'JPEG / JPG' : ext.toUpperCase()}
            </label>)}
          </div>
        </FormRow>
        <div className="pref-risk">
          <label><input type="checkbox" checked={allowAll}
            onChange={e => e.target.checked ? setConfirmAll(true) : update('media_allow_all', 'false')} />
            {t('allowAllTypes')}</label>
          <p>{t('allTypesWarning')}</p>
        </div>
        <ConfirmDialog open={confirmAll} title={t('allowAllTypes')} message={t('allTypesWarning')}
          confirmText={t('confirmAllTypes')} onClose={() => setConfirmAll(false)}
          onConfirm={() => update('media_allow_all', 'true')} />
      </>}

      {group === 'contentRevisions' && <>
        <FormRow label={t('revisionMaxCount')} hint={t('revisionMaxCountHint')}>
          <Input
            type="number"
            min={0}
            value={kv.post_revision_max_count ?? '10'}
            onChange={(e) => update('post_revision_max_count', e.target.value)}
          />
        </FormRow>
      </>}

      {group === 'themeAppearance' && <>
        <div className="pref-grid">
          <div style={{ display: 'flex', flexDirection: 'column' as const, gap: '18px' }}>
            <FormRow label={t('currentTheme')}>
              <Select value={kv.active_theme || activeThemeOptions[0]?.value || 'default'}
                onChange={(e) => update('active_theme', e.target.value)}>
                {activeThemeOptions.map((o) => <SelectItem key={o.value} value={o.value}>{o.label}</SelectItem>)}
              </Select>
            </FormRow>
          </div>
          <div style={{ display: 'flex', flexDirection: 'column' as const, gap: '18px' }}>
            <FormRow label={t('defaultMode')}>
              <Select value={kv.theme_default_mode || 'system'} onChange={(e) => update('theme_default_mode', e.target.value)}>
                <SelectItem value="system">{t('modeSystem')}</SelectItem><SelectItem value="light">{t('modeLight')}</SelectItem><SelectItem value="dark">{t('modeDark')}</SelectItem>
              </Select>
            </FormRow>
          </div>
        </div>

        <div className="pref-grid">
          {themes.map(({manifest:m}) => <button key={m.slug} className="pref-theme" aria-pressed={kv.active_theme===m.slug}
            onClick={()=>update('active_theme',m.slug)}>
            <strong>{m.name} · v{m.version}</strong><small>{m.slug} · {m.author}</small><span>{m.description}</span>
          </button>)}
        </div>
      </>}

      {group === 'trashCleanup' && <>
        <div className="pref-grid">
          <FormRow label={t('retentionDays')} hint={t('retentionDaysHint')}>
            <NumberWheelPicker
              value={parseInt(kv.trash_retention_days || '30')}
              min={1}
              max={90}
              suffix={zh ? "天" : "days"}
              onChange={(val) => update('trash_retention_days', val.toString())}
            />
          </FormRow>

          <FormRow label={t('cleanupTime')} hint={t('cleanupTimeHint') + (zh ? ' 修改清理时刻或时区后需重启服务生效。' : ' Restart the server to apply scheduling changes.')}>
            <TimePicker
              hour={parseInt(kv.trash_cleanup_hour || '3')}
              minute={parseInt(kv.trash_cleanup_minute || '0')}
              onChange={(h, m) => {
                update('trash_cleanup_hour', h.toString());
                update('trash_cleanup_minute', m.toString());
              }}
            />
          </FormRow>
        </div>
      </>}

      {group === 'uiSettings' && <>
        <FormRow label={t('interfaceLanguage')}>
          <Select value={lang} onChange={(e) => languageMutation.mutate(e.target.value as 'zh' | 'en')}>
            <SelectItem value="zh">{t('languageZh')}</SelectItem>
            <SelectItem value="en">{t('languageEn')}</SelectItem>
          </Select>
        </FormRow>
      </>}

        </fieldset>
      </div>}
      <SlotRenderer target="settings.sub_section" />
    </>
  );
}
