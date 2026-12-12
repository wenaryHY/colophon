import { ThemeSample } from './ThemeSample';
import { useMemo, useRef, useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { useQuery, useMutation } from '@tanstack/react-query';
import { PageHeader } from '../components/PageHeader';
import { Button } from '../components/Button';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { apiData, API_PREFIX, deleteTheme, getQueryClient, uploadTheme } from '../lib/api';
import type { ThemeSummary } from '../types';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';

const labelMap = (t: (key: string) => string): Record<string, string> => ({
  text: t('fieldTypeText'),
  color: t('fieldTypeColor'),
  select: t('fieldTypeSelect'),
  number: t('fieldTypeNumber'),
});

export default function Themes() {
  const navigate = useNavigate();
  const toast = useToast();
  const { t, format } = useI18n();
  const [activatingSlug, setActivatingSlug] = useState<string | null>(null);
  const [isUploading, setIsUploading] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<{ slug: string; name: string } | null>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);

  const { data: themes = [], isLoading, isError } = useQuery({
    queryKey: ['themes'],
    queryFn: () => apiData<ThemeSummary[]>(`${API_PREFIX}/admin/themes`),
  });

  const activateMutation = useMutation({
    mutationFn: (slug: string) =>
      apiData(`${API_PREFIX}/admin/themes/${slug}/activate`, { method: 'POST' }),
    onSuccess: () => {
      toast(t('switchThemeSuccess'), 'success');
      setActivatingSlug(null);
      getQueryClient().invalidateQueries({ queryKey: ['themes'] });
      getQueryClient().invalidateQueries({ queryKey: ['section-layout'] });
    },
    onError: (error) => {
      toast(error instanceof Error ? error.message : t('switchThemeFailed'), 'error');
      setActivatingSlug(null);
    },
  });

  const handleActivate = (slug: string) => {
    setActivatingSlug(slug);
    activateMutation.mutate(slug);
  };

  const deleteMutation = useMutation({
    mutationFn: (slug: string) => deleteTheme(slug),
    onSuccess: () => {
      toast(t('deleteThemeSuccess'), 'success');
      getQueryClient().invalidateQueries({ queryKey: ['themes'] });
      getQueryClient().invalidateQueries({ queryKey: ['section-layout'] });
    },
    onError: (error: Error) => {
      toast(error.message || t('deleteThemeFailed'), 'error');
    },
  });

  const handleDeleteClick = (slug: string, name: string) => {
    setDeleteTarget({ slug, name });
  };

  const handleConfirmDelete = () => {
    if (!deleteTarget) return;
    deleteMutation.mutate(deleteTarget.slug);
    setDeleteTarget(null);
  };

  const FILE_SIZE_MAX_BYTES = 100 * 1024 * 1024;

  const handleFileChange = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) return;

    if (file.size > FILE_SIZE_MAX_BYTES) {
      toast(t('uploadThemeFileTooLarge'), 'error');
      event.target.value = '';
      return;
    }

    setIsUploading(true);
    try {
      await uploadTheme(file);
      toast(t('uploadThemeSuccess'), 'success');
      getQueryClient().invalidateQueries({ queryKey: ['themes'] });
      getQueryClient().invalidateQueries({ queryKey: ['section-layout'] });
    } catch (error) {
      const message = error instanceof Error ? error.message : t('uploadThemeFailed');
      toast(message, 'error');
    } finally {
      setIsUploading(false);
      event.target.value = '';
    }
  };

  const handleUploadClick = () => {
    fileInputRef.current?.click();
  };

  const activeTheme = useMemo(() => themes.find((item) => item.active), [themes]);

  return (
    <div className="theme-page">
      <input
        ref={fileInputRef}
        type="file"
        accept=".zip"
        style={{ display: 'none' }}
        onChange={(e) => { void handleFileChange(e); }}
      />
      <PageHeader
        title={t('themesTitle')}
        subtitle={t('themesSubtitle')}
        actions={
          <>
            <Button variant="ghost" onClick={() => navigate('/themes/home-layout')}>
              {t('homeLayout', 'Homepage sections')}
            </Button>
            <Button onClick={handleUploadClick} loading={isUploading}>
              {isUploading ? t('uploading') : t('uploadThemeButton')}
            </Button>
            <Button variant="ghost" onClick={() => getQueryClient().invalidateQueries({ queryKey: ['themes'] })} disabled={isLoading || isUploading} loading={isLoading}>
              {t('refreshThemes')}
            </Button>
          </>
        }
      />

      <div className="theme-overview">
        <span>{t('scannedThemeCount')} · {themes.length}</span>
        <span>{t('activeThemeLabel')} · {activeTheme?.manifest.name || t('notSet')}</span>
      </div>
      {isError ? <p role="alert">{t('loadFailed')}</p> : !isLoading && !themes.length && <p>{t('noThemes')}</p>}
      <section className="theme-gallery" aria-label={t('installedThemesTitle')}>
        {themes.map(({ manifest: m, active }) => (
          <article key={m.slug} data-active={active}>
            <div className="theme-cover">
              <ThemeSample slug={m.slug} />
              {active && <span>{t('inUse')}</span>}
            </div>
            <div className="theme-caption"><h2>{m.name}</h2><code>v{m.version}</code></div>
            <p>{m.description || t('noDescription')}</p>
            <details>
              <summary>{format('configCountLabel', { count: Object.keys(m.config || {}).length })}</summary>
              <p>{m.slug} · {format('authorLabel', { value: m.author || t('unknown') })}</p>
              <p>{format('minVersionLabel', { value: m.min_colophon_version || t('undeclared') })}</p>
              {Object.entries(m.config ?? {}).map(([key, field]) => <div key={key}>{key} · {labelMap(t)[field.type] || field.type}</div>)}
            </details>
            <div className="theme-buttons">
              <Button variant="ghost" onClick={() => navigate('/themes/' + m.slug)}>{t('themeDetail')}</Button>
              {active ? <Link className="theme-arrange" to="/themes/home-layout">{t('homeLayout')}</Link> :
                <Button disabled={activatingSlug !== null || deleteMutation.isPending}
                  loading={activatingSlug === m.slug} onClick={() => handleActivate(m.slug)}>{t('enableTheme')}</Button>}
              {!active && m.slug !== 'default' && <Button variant="danger" disabled={!!activatingSlug || deleteMutation.isPending}
                onClick={() => handleDeleteClick(m.slug, m.name)}>{t('deleteThemeButton')}</Button>}
            </div>
          </article>
        ))}
      </section>

      <ConfirmDialog
        open={!!deleteTarget}
        onClose={() => setDeleteTarget(null)}
        onConfirm={handleConfirmDelete}
        title={t('deleteThemeTitle')}
        message={format('deleteThemeMessage', { name: deleteTarget?.name || '' })}
        variant="danger"
        confirmText={t('deleteThemeButton')}
      />
    </div>
  );
}
