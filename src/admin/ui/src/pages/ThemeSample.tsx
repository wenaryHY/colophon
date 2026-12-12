import { useState } from 'react';
import { usePreviewFetch } from '../preview/usePreviewFetch';
import { useI18n } from '../i18n';
import './themes.css';

export function ThemeSample({ slug, config }: { slug: string; config?: Record<string, unknown> }) {
  const { lang, t } = useI18n();
  const zh = lang === 'zh';
  const [version, retry] = useState(0);
  const { html, error, loading } = usePreviewFetch('theme', {
    content_type: 'post',
    content: zh ? '## 让文字成为主角\n\n记录创作、设计与技术。\n\n> 从一页空白开始。' : '## A place for words\n\nNotes on writing, design and engineering.\n\n> Start with a blank page.',
  }, { theme_slug: slug, theme_config: JSON.stringify(config) }, version);
  return <div className="theme-sample" aria-busy={loading}>
    {error ? <button className="collection-quiet" onClick={() => retry(n => n + 1)}>{zh ? '预览失败，点击重试' : 'Preview failed · Retry'}</button>
      : html ? <iframe title={slug + (zh ? ' 主题预览' : ' theme preview')} tabIndex={config ? 0 : -1} sandbox="allow-same-origin" loading="lazy" srcDoc={html} />
        : <span>{t('loading')}</span>}
  </div>;
}
