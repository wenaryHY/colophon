import { ThemeSample } from './ThemeSample';
import { useState, useEffect, useRef } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { useQuery, useMutation } from '@tanstack/react-query';
import { PageHeader } from '../components/PageHeader';
import { Button } from '../components/Button';
import { Input } from '../components/Input';
import { Select, SelectItem } from '../components/Select';
import { getThemeDetail, saveThemeConfig, activateTheme } from '../lib/api';
import { getQueryClient } from '../lib/api';
import type { ThemeConfigField } from '../types';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';
import { usePreview } from '../preview';

const emptyConfig: Record<string, unknown> = {};

export default function ThemeDetail() {
  const { slug } = useParams<{ slug: string }>();
  return <ThemeEditor key={slug} slug={slug} />;
}

function ThemeEditor({ slug }: { slug?: string }) {
  const navigate = useNavigate();
  const toast = useToast();
  const { t, format } = useI18n();

  const [saving, setSaving] = useState(false);
  const [activating, setActivating] = useState(false);
  const [formData, setFormData] = useState<Record<string, unknown> | null>(null);

  // 预览上下文
  const { registerScene, unregisterScene, refresh } = usePreview();

  const { data: detail, isLoading } = useQuery({
    queryKey: ['theme-detail', slug],
    queryFn: () => getThemeDetail(slug!),
    enabled: !!slug,
    staleTime: 0,
  });

  const currentFormData = formData ?? detail?.config ?? emptyConfig;

  // 用 ref 保持最新数据，避免频繁重新注册场景
  const currentFormDataRef = useRef(currentFormData);
  useEffect(() => { currentFormDataRef.current = currentFormData; }, [currentFormData]);
  const slugRef = useRef(slug);
  useEffect(() => { slugRef.current = slug; }, [slug]);

  // 注册预览场景
  useEffect(() => {
    if (detail) {
      registerScene('theme-detail', {
        getRequestParams: () => ({
          content: '# 主题预览\n\n这是预览文本，用于展示当前主题的渲染效果。\n\n## 标题示例\n\n这是一段正文内容。\n\n> 这是一段引用。\n\n- 列表项一\n- 列表项二\n- 列表项三',
          content_type: 'post',
        }),
        getThemeParams: () => ({
          theme_slug: slugRef.current ?? 'default',
          theme_config: JSON.stringify(currentFormDataRef.current),
        }),
      });
    }
    return () => unregisterScene();
  }, [detail, registerScene, unregisterScene]);

  // formData 变化时触发预览刷新
  useEffect(() => {
    if (detail) {
      refresh();
    }
  }, [currentFormData, detail, refresh]);

  const saveMutation = useMutation({
    mutationFn: async () => {
      if (!slug) return;
      await saveThemeConfig(slug, currentFormData);
      return currentFormData;
    },
    onSuccess: saved => {
      if (saved && detail) getQueryClient().setQueryData(['theme-detail', slug], { ...detail, config: saved });
      setFormData(current => current === saved ? null : current);
      toast(t('saveThemeConfigSuccess'), 'success');
      setSaving(false);
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('saveThemeConfigFailed'), 'error');
      setSaving(false);
    },
  });

  const activateMutation = useMutation({
    mutationFn: async () => {
      if (!slug) return;
      await activateTheme(slug);
    },
    onSuccess: () => {
      toast(t('activateThemeSuccess'), 'success');
      setActivating(false);
      getQueryClient().invalidateQueries({ queryKey: ['section-layout'] });
      getQueryClient().invalidateQueries({ queryKey: ['theme-detail', slug] });
      getQueryClient().invalidateQueries({ queryKey: ['themes'] });
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('activateThemeFailed'), 'error');
      setActivating(false);
    },
  });

  function handleSave() {
    setSaving(true);
    saveMutation.mutate();
  }

  function handleActivate() {
    setActivating(true);
    activateMutation.mutate();
  }

  if (isLoading) {
    return <div style={{ padding: '20px', textAlign: 'center' }}>{t('loading')}</div>;
  }

  if (!detail) {
    return <div style={{ padding: '20px', textAlign: 'center', color: 'var(--md-outline)' }}>{t('themeNotFound')}</div>;
  }

  const { manifest, schema } = detail;

  return (
    <div className="theme-page">
      <PageHeader title={manifest.name} subtitle={manifest.description}
        actions={<>
          <Button variant="ghost" onClick={() => navigate('/themes')}>{t('backToList')}</Button>
          <Button onClick={handleActivate} loading={activating}>{t('activateTheme')}</Button>
        </>} />
      <div className="theme-workspace">
        <section className="theme-settings">
          <h2>{t('themeInfo')}</h2>
          <dl>
            {[[t('identifierLabel'), manifest.slug], [t('versionLabel'), 'v' + manifest.version],
              [t('authorText'), manifest.author || t('unknown')], [t('minVersionText'), manifest.min_colophon_version || t('undeclared')]]
              .map(([key, value]) => <div key={key}><dt>{key}</dt><dd>{value}</dd></div>)}
          </dl>
          {Object.keys(schema).length > 0 && <>
            <h2>{t('themeConfig')}</h2>
            <p>{t('themeConfigDesc')}</p>
            {Object.entries(schema).map(([key, field]) => (
              <ThemeConfigFieldInput key={key} field={field} value={currentFormData[key]}
                onChange={val => setFormData({ ...currentFormData, [key]: val })} t={t} format={format} />
            ))}
            <div className="theme-buttons">
              <Button onClick={handleSave} loading={saving}>{t('saveConfig')}</Button>
              <Button onClick={() => setFormData(null)} variant="ghost" disabled={saving}>{t('resetConfig')}</Button>
            </div>
          </>}
        </section>
        <ThemeSample slug={manifest.slug} config={currentFormData} />
      </div>
    </div>
  );
}

interface ThemeConfigFieldInputProps {
  field: ThemeConfigField;
  value: unknown;
  onChange: (val: unknown) => void;
  t: (key: string) => string;
  format: (key: string, params?: Record<string, string | number>, fallback?: string) => string;
}

function ThemeConfigFieldInput({ field, value, onChange, t, format }: ThemeConfigFieldInputProps) {
  if (field.type === 'text') {
    return (
      <Input
        label={field.label}
        value={(value as string) ?? field.default ?? ''}
        onChange={(e) => onChange(e.target.value)}
        placeholder={field.default ? format('defaultValuePrefix', { value: field.default }) : ''}
      />
    );
  }

  if (field.type === 'color') {
    return (
      <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
        <label style={{ fontSize: '13px', fontWeight: 600, color: 'var(--md-on-surface-variant)' }}>
          {field.label}
        </label>
        <div style={{ display: 'flex', gap: '12px', alignItems: 'center' }}>
          <input
            type="color"
            value={(value as string) ?? field.default ?? '#000000'}
            onChange={(e) => onChange(e.target.value)}
            style={{
              width: '60px',
              height: '40px',
              border: 'none',
              borderRadius: 'var(--radius-md)',
              cursor: 'pointer',
              background: 'var(--md-surface-container)',
            }}
          />
          <span style={{ fontSize: '13px', color: 'var(--md-on-surface-variant)', fontFamily: 'monospace' }}>
            {(value as string) ?? field.default ?? '#000000'}
          </span>
        </div>
      </div>
    );
  }

  if (field.type === 'number') {
    return (
      <Input
        label={field.label}
        type="number"
        value={(value as number) ?? field.default ?? 0}
        onChange={(e) => onChange(e.target.valueAsNumber || 0)}
        placeholder={field.default ? format('defaultValuePrefix', { value: field.default }) : ''}
      />
    );
  }

  if (field.type === 'select') {
    return (
      <Select
        label={field.label}
        value={(value as string) ?? field.default ?? ''}
        onChange={(e) => onChange(e.target.value)}
      >
        <SelectItem value="__none__">{t('pleaseSelectOption')}</SelectItem>
        {field.options.map((opt) => (
          <SelectItem key={opt.value} value={opt.value}>
            {opt.label}
          </SelectItem>
        ))}
      </Select>
    );
  }

  return null;
}
