import { Maximize2, Minimize2 } from 'lucide-react';
import { usePostEditor } from '../hooks/usePostEditor';
import { useState, useEffect, useRef, useCallback } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import { EditorProperties } from '../components/EditorProperties';
import { DocumentCover } from '../components/DocumentCover';
import { HtmlSourceField } from '../components/HtmlSourceField';
import { EditorSaveButton } from '../components/EditorSaveButton';
import { DialogSurface } from '../components/DialogSurface';

import { Button } from '../components/Button';
import { Input } from '../components/Input';
import { Modal } from '../components/Modal';
import { MarkdownEditor } from '../components/MarkdownEditor';
import type { EditorMode, MarkdownEditorHandle } from '../components/MarkdownEditor/MarkdownEditor';
import { RevisionPanel } from '../components/RevisionPanel';
import { IconFileText, IconPencil, IconArrowLeft, IconEye, IconSettings, IconX } from '../components/Icons';
import { useI18n } from '../i18n';
import { usePreview, SESSION_STORAGE_KEY_FOR_PREVIEW_PARAMETERS_PASSED_TO_NEW_TAB } from '../preview';



// —————————————————————————————— 样式常量 ——————————————————————————————

const TOOL_BTN_STYLE: React.CSSProperties = {
  display: 'flex', alignItems: 'center', justifyContent: 'center',
  minWidth: 44, height: 44, padding: '0 10px',
  border: 'none', background: 'transparent',
  color: 'var(--md-on-surface-variant)',
  fontFamily: "'Plus Jakarta Sans', sans-serif",
  fontSize: '0.875rem', fontWeight: 600,
  cursor: 'pointer', borderRadius: 'var(--radius-sm)',
  transition: 'all var(--transition-fast)',
  WebkitTapHighlightColor: 'transparent',
  touchAction: 'manipulation', userSelect: 'none', whiteSpace: 'nowrap',
};

// —————————————————————————————— 工具函数 ——————————————————————————————

/** 纯文本字数统计 */
function countWords(text: string): { chars: number; readMinutes: number } {
  const cjk = (text.match(/[\u4e00-\u9fff\u3400-\u4dbf]/g) || []).length;
  const withoutCjk = text.replace(/[\u4e00-\u9fff\u3400-\u4dbf]/g, ' ');
  const enWords = withoutCjk.split(/\s+/).filter(Boolean).length;
  const total = cjk + enWords;
  return { chars: total, readMinutes: total === 0 ? 0 : Math.ceil(total / 300) };
}

function BottomToolbar({
  expanded, onToggleExpand,
  onInsertHeading, onInsertQuote, onInsertList,
  onInsertLink, onInsertCode,
}: {
  expanded: boolean;
  onToggleExpand: () => void;
  onInsertHeading: (level: number) => void;
  onInsertQuote: () => void;
  onInsertList: (type: 'unordered' | 'ordered') => void;
  onInsertLink: (url: string) => void;
  onInsertCode: () => void;
}) {
  const [headingOpen, setHeadingOpen] = useState(false);
  const [listOpen, setListOpen] = useState(false);
  const [linkOpen, setLinkOpen] = useState(false);
  const [linkUrl, setLinkUrl] = useState('');

  return (
    <div style={{
      position: 'relative', zIndex: 20,
      background: 'color-mix(in srgb, var(--card) 92%, transparent)',
      backdropFilter: 'blur(20px)', WebkitBackdropFilter: 'blur(20px)',
      borderTop: '1px solid var(--md-outline-variant)',
      boxShadow: 'var(--md-elevation-2)',
      userSelect: 'none', flexShrink: 0,
    }}>
      <button type="button" className="document-source-trigger" onClick={onToggleExpand} aria-expanded={expanded}>
        Markdown · {expanded ? '−' : '+'}
      </button>
      <div style={{
        display: expanded ? 'flex' : 'none', flexWrap: 'wrap', gap: 2,
        padding: '0 12px 8px',
        borderTop: expanded ? '1px solid var(--md-outline-variant)' : 'none',
        paddingTop: expanded ? 8 : 0,
        maxHeight: expanded ? 200 : 0,
        opacity: expanded ? 1 : 0,
        overflow: expanded ? 'visible' : 'hidden',
        transition: 'max-height 0.25s ease, opacity 0.2s ease, padding 0.25s ease',
      }}>
        {/* H 下拉 */}
        <div style={{ position: 'relative' }}>
          <button onClick={() => setHeadingOpen(!headingOpen)} style={TOOL_BTN_STYLE} aria-label="标题">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round"><path d="M4 4v16M20 4v16M4 12h16"/></svg>
          </button>
          {headingOpen && (
            <>
              <div onClick={() => setHeadingOpen(false)} style={{ position: 'fixed', inset: 0, zIndex: 199 }} />
              <div style={{
                position: 'absolute', bottom: '100%', left: 0, marginBottom: 8,
                background: 'var(--md-surface)', borderRadius: 'var(--radius-md)',
                boxShadow: 'var(--md-elevation-3)', padding: 8, minWidth: 180,
                maxWidth: 'calc(100vw - 32px)', zIndex: 200,
              }}>
                {(['H1','H2','H3','H4','H5','H6'] as const).map((h, i) => (
                  <button key={h} onClick={() => { setHeadingOpen(false); onInsertHeading(i + 1); }} style={{
                    display: 'flex', alignItems: 'center', justifyContent: 'space-between',
                    width: '100%', padding: '10px 12px', border: 'none', background: 'transparent',
                    cursor: 'pointer', borderRadius: 'var(--radius-sm)', fontSize: 14, color: 'var(--md-on-surface)',
                  }}>
                    <span style={{ fontFamily: "'Manrope', sans-serif", fontWeight: 700, fontSize: i < 2 ? 18 : i < 4 ? 16 : 14 }}>{h}</span>
                    <span style={{ color: 'var(--md-on-surface-muted)', fontSize: 12 }}>标题 {i + 1}</span>
                  </button>
                ))}
              </div>
            </>
          )}
        </div>

        {/* 引用 */}
        <button onClick={onInsertQuote} style={TOOL_BTN_STYLE} aria-label="引用">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" style={{ opacity: 0.8 }}><path d="M6 17h3l2-4V7H5v6h3zm8 0h3l2-4V7h-6v6h3z"/></svg>
        </button>

        {/* 列表下拉 */}
        <div style={{ position: 'relative' }}>
          <button onClick={() => setListOpen(!listOpen)} style={TOOL_BTN_STYLE} aria-label="列表">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><line x1="8" y1="6" x2="20" y2="6"/><line x1="8" y1="12" x2="20" y2="12"/><line x1="8" y1="18" x2="20" y2="18"/><circle cx="4" cy="6" r="1.5"/><circle cx="4" cy="12" r="1.5"/><circle cx="4" cy="18" r="1.5"/></svg>
          </button>
          {listOpen && (
            <>
              <div onClick={() => setListOpen(false)} style={{ position: 'fixed', inset: 0, zIndex: 199 }} />
              <div style={{
                position: 'absolute', bottom: '100%', left: 0, marginBottom: 8,
                background: 'var(--md-surface)', borderRadius: 'var(--radius-md)',
                boxShadow: 'var(--md-elevation-3)', padding: 8, minWidth: 160,
                maxWidth: 'calc(100vw - 32px)', zIndex: 200,
              }}>
                <button onClick={() => { setListOpen(false); onInsertList('unordered'); }} style={{
                  display: 'flex', alignItems: 'center', gap: 10, width: '100%',
                  padding: '10px 12px', border: 'none', background: 'transparent', cursor: 'pointer',
                  borderRadius: 'var(--radius-sm)', fontSize: 14, color: 'var(--md-on-surface)',
                }}>
                  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2"><line x1="8" y1="6" x2="20" y2="6"/><line x1="8" y1="12" x2="20" y2="12"/><line x1="8" y1="18" x2="20" y2="18"/><circle cx="4" cy="6" r="1.5"/><circle cx="4" cy="12" r="1.5"/><circle cx="4" cy="18" r="1.5"/></svg>
                  <span>无序列表</span>
                </button>
                <button onClick={() => { setListOpen(false); onInsertList('ordered'); }} style={{
                  display: 'flex', alignItems: 'center', gap: 10, width: '100%',
                  padding: '10px 12px', border: 'none', background: 'transparent', cursor: 'pointer',
                  borderRadius: 'var(--radius-sm)', fontSize: 14, color: 'var(--md-on-surface)',
                }}>
                  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2"><line x1="10" y1="6" x2="20" y2="6"/><line x1="10" y1="12" x2="20" y2="12"/><line x1="10" y1="18" x2="20" y2="18"/><path d="M4 5h1v4M4 10h2M3 15l2-2v4"/></svg>
                  <span>有序列表</span>
                </button>
              </div>
            </>
          )}
        </div>

        {/* 链接下拉 */}
        <div style={{ position: 'relative' }}>
          <button onClick={() => setLinkOpen(!linkOpen)} style={TOOL_BTN_STYLE} aria-label="插入链接">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>
          </button>
          {linkOpen && (
            <>
              <div onClick={() => setLinkOpen(false)} style={{ position: 'fixed', inset: 0, zIndex: 199 }} />
              <div style={{
                position: 'absolute', bottom: '100%', right: 0, marginBottom: 8,
                background: 'var(--md-surface)', borderRadius: 'var(--radius-md)',
                boxShadow: 'var(--md-elevation-3)', padding: 12, minWidth: 260,
                maxWidth: 'calc(100vw - 32px)', zIndex: 200,
              }}>
                <div style={{ fontSize: 12, fontWeight: 600, color: 'var(--md-on-surface-variant)', textTransform: 'uppercase', letterSpacing: '0.05em', marginBottom: 8 }}>链接</div>
                <input
                  type="url"
                  placeholder="粘贴链接地址..."
                  autoComplete="url"
                  value={linkUrl}
                  onChange={e => setLinkUrl(e.target.value)}
                  style={{
                    width: '100%', padding: '10px 12px',
                    border: '1px solid var(--md-outline-variant)',
                    borderRadius: 'var(--radius-sm)', fontSize: 14,
                    color: 'var(--md-on-surface)',
                    background: 'var(--md-surface-container-low)',
                    outline: 'none', boxSizing: 'border-box',
                  }}
                />
                <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end', marginTop: 8 }}>
                  <button onClick={() => { setLinkOpen(false); setLinkUrl(''); }} style={{
                    padding: '8px 16px', border: 'none', borderRadius: 'var(--radius-full)',
                    fontSize: 13, fontWeight: 600, background: 'transparent',
                    color: 'var(--md-on-surface-muted)', cursor: 'pointer',
                  }}>移除</button>
                  <button onClick={() => { if (linkUrl.trim()) { onInsertLink(linkUrl.trim()); } setLinkOpen(false); setLinkUrl(''); }} style={{
                    padding: '8px 16px', border: 'none', borderRadius: 'var(--radius-full)',
                    fontSize: 13, fontWeight: 600, background: 'var(--md-primary)',
                    color: '#fff', cursor: 'pointer',
                  }}>应用</button>
                </div>
              </div>
            </>
          )}
        </div>

        {/* 代码 */}
        <button onClick={onInsertCode} style={TOOL_BTN_STYLE} aria-label="代码">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round"><path d="m8 6-6 6 6 6"/><path d="m16 6 6 6-6 6"/></svg>
        </button>

      </div>
    </div>
  );
}

/** 预览底部 Sheet */
function PreviewSheet({
  previewMode, setPreviewMode, onClose, preview,
}: {
  previewMode: 'content' | 'theme';
  setPreviewMode: (m: 'content' | 'theme') => void;
  onClose: () => void;
  preview: {
    openInNewTab: (mode?: 'content' | 'theme') => void;
    getRequestParams: () => { content: string; content_type: string } | null;
    getThemeParams: () => { theme_slug: string; theme_config?: string } | null;
  };
}) {
  const [readyMode, setReadyMode] = useState<string | null>(null);

  const { getRequestParams, getThemeParams } = preview;

  // 每次打开或切换模式时：先清旧 sessionStorage，写入新参数，再加载 iframe
  useEffect(() => {
    sessionStorage.removeItem(SESSION_STORAGE_KEY_FOR_PREVIEW_PARAMETERS_PASSED_TO_NEW_TAB);

    const requestParams = getRequestParams();
    const themeParams = getThemeParams();
    const previewData = {
      mode: previewMode,
      content: requestParams?.content || '',
      content_type: requestParams?.content_type || 'post',
      theme_slug: themeParams?.theme_slug || '',
      theme_config: themeParams?.theme_config || '',
    };

    sessionStorage.setItem(
      SESSION_STORAGE_KEY_FOR_PREVIEW_PARAMETERS_PASSED_TO_NEW_TAB,
      JSON.stringify(previewData),
    );

    // 延迟一帧确保 sessionStorage 写入后再渲染 iframe
    const timer = setTimeout(() => setReadyMode(previewMode), 50);
    return () => clearTimeout(timer);
  }, [previewMode, getRequestParams, getThemeParams]);

  const { t, lang } = useI18n();
  return (
    <DialogSurface className="document-property-sheet document-preview-sheet" labelledBy="mobile-preview-title" onClose={onClose}>
        <h2 className="sr-only" id="mobile-preview-title">{t('previewLabel')}</h2>
        {/* Header */}
        <div style={{
          display: 'flex', alignItems: 'center', justifyContent: 'space-between',
          padding: '12px 24px 8px', flexShrink: 0,
        }}>
          {/* 内容/主题切换 */}
          <div style={{ display: 'flex', gap: 0, background: 'var(--md-surface-container)', padding: 3, borderRadius: 'var(--radius-full)' }}>
            <button onClick={() => setPreviewMode('content')} style={{
              padding: '6px 16px', borderRadius: 'var(--radius-full)', border: 'none', cursor: 'pointer',
              fontSize: '12.5px', fontWeight: previewMode === 'content' ? 600 : 400,
              background: previewMode === 'content' ? 'var(--md-surface-container-lowest)' : 'transparent',
              color: previewMode === 'content' ? 'var(--md-on-surface)' : 'var(--md-on-surface-variant)',
            }}>
              {lang === 'zh' ? '内容预览' : 'Content preview'}
            </button>
            <button onClick={() => setPreviewMode('theme')} style={{
              padding: '6px 16px', borderRadius: 'var(--radius-full)', border: 'none', cursor: 'pointer',
              fontSize: '12.5px', fontWeight: previewMode === 'theme' ? 600 : 400,
              background: previewMode === 'theme' ? 'var(--md-surface-container-lowest)' : 'transparent',
              color: previewMode === 'theme' ? 'var(--md-on-surface)' : 'var(--md-on-surface-variant)',
            }}>
              {lang === 'zh' ? '主题预览' : 'Theme preview'}
            </button>
          </div>
          <button type="button" data-initial-focus onClick={onClose} style={{
            display: 'flex', alignItems: 'center', justifyContent: 'center',
            width: 36, height: 36, border: 'none', background: 'transparent',
            color: 'var(--md-on-surface-muted)', cursor: 'pointer',
            borderRadius: 'var(--radius-full)', fontSize: '1.25rem',
          }} aria-label={t('close')}>
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><path d="M18 6 6 18M6 6l12 12"/></svg>
          </button>
        </div>

        {/* Body — 使用 iframe 加载预览（sessionStorage 就绪后才渲染） */}
        <div style={{ flex: 1, overflow: 'hidden', position: 'relative', minHeight: 300 }}>
          {readyMode === previewMode ? (
            <iframe
              key={previewMode}
              src={`/preview?mode=${previewMode}`}
              style={{ width: '100%', height: '100%', border: 'none' }}
              title={t('previewLabel')}
            />
          ) : (
            <div style={{
              display: 'flex', alignItems: 'center', justifyContent: 'center',
              height: '100%', color: 'var(--md-on-surface-variant)', fontSize: '14px',
            }}>
              {t('loading')}
            </div>
          )}
        </div>

        {/* Footer */}
        <div style={{
          padding: '12px 24px', flexShrink: 0,
          borderTop: '1px solid var(--md-outline-variant)',
          paddingBottom: 'calc(env(safe-area-inset-bottom, 12px) + 12px)',
        }}>
          <button
            onClick={() => preview.openInNewTab(previewMode)}
            style={{
              display: 'flex', alignItems: 'center', justifyContent: 'center', gap: 8,
              width: '100%', padding: '14px 0',
              background: 'var(--md-surface-container)', color: 'var(--md-on-surface)',
              fontFamily: "'Plus Jakarta Sans', sans-serif", fontSize: '0.938rem', fontWeight: 600,
              border: 'none', borderRadius: 'var(--radius-full)', cursor: 'pointer',
              minHeight: 48,
            }}
          >
            {lang === 'zh' ? '在新标签页查看' : 'Open in new tab'}
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><path d="M15 3h6v6"/><path d="M10 14 21 3"/></svg>
          </button>
        </div>
    </DialogSurface>
  );
}

// —————————————————————————————— 主组件 ——————————————————————————————

export default function PostEditorMobile() {
  const { id } = useParams<{ id: string }>();
  return <MobilePostEditor key={id ?? 'new'} id={id} />;
}

function MobilePostEditor({ id }: { id?: string }) {
  const navigate = useNavigate();
  const { t, format, lang } = useI18n();
  const editor = usePostEditor(id);
  const { isEdit, post, title, setTitle, content, setContent, setContentHtml,
    contentDocument, setContentDocument, status, contentType, setContentType,
    pageEditMode, customHtmlFile, setCustomHtmlFile, renderModeChoice,
    draftRecovery, recoverDraft, discardDraft, isAutoSaving, lastSavedAt,
    reloadRevision, postLoading, postError } = editor;
  const propertiesLabel = lang === 'zh' ? '文档属性' : 'Document properties';

  const editorRef = useRef<MarkdownEditorHandle>(null);
  const insertMarkdownToEditor = useCallback((text: string) => editorRef.current?.insertMarkdown(text), []);

  // 移动端特有 state
  const [editorMode, setEditorMode] = useState<EditorMode>('wysiwyg');
  const [propertiesOpen, setPropertiesOpen] = useState(false);
  const [focusMode, setFocusMode] = useState(false);
  const [modeTarget, setModeTarget] = useState<HTMLDivElement | null>(null);
  const [toolbarTarget, setToolbarTarget] = useState<HTMLDivElement | null>(null);
  useEffect(() => {
    if (!focusMode) return;
    const exitFocus = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !event.defaultPrevented && !document.querySelector('dialog[open]')) {
        setFocusMode(false);
      }
    };
    window.addEventListener('keydown', exitFocus);
    return () => window.removeEventListener('keydown', exitFocus);
  }, [focusMode]);
  const [revisionOpen, setRevisionOpen] = useState(false);
  const [showPreviewSheet, setShowPreviewSheet] = useState(false);
  const [previewMode, setPreviewMode] = useState<'content' | 'theme'>('content');
  const [toolbarExpanded, setToolbarExpanded] = useState(false);

  // 预览上下文
  const preview = usePreview();
  const { registerScene, unregisterScene, refresh } = preview;

  // 用 ref 保持最新 content，避免频繁重新注册场景
  const contentRef = useRef(content);
  useEffect(() => { contentRef.current = content; }, [content]);

  // 用 ref 保持 pageEditMode，getRequestParams 中判断是否自定义HTML模式
  const pageEditModeRef = useRef(pageEditMode);
  useEffect(() => { pageEditModeRef.current = pageEditMode; }, [pageEditMode]);

  // 注册预览场景
  useEffect(() => {
    registerScene('post-editor', {
      getRequestParams: () => {
        let previewContent = contentRef.current;
        if (!previewContent && contentType === 'page' && pageEditModeRef.current === 'custom_html') {
          previewContent = '# 自定义HTML页面预览\n\n当前页面使用自定义HTML模式渲染，预览功能暂不支持自定义HTML。';
        }
        return {
          content: previewContent,
          content_type: contentType,
        };
      },
      getThemeParams: () => ({
        theme_slug: 'default',
      }),
    });
    return () => unregisterScene();
  }, [contentType, registerScene, unregisterScene]);

  // 内容变化时触发预览刷新
  useEffect(() => {
    refresh();
  }, [content, refresh]);

  // 字数统计
  const wordCountInfo = countWords(content);

  // —————————————————————————————— 工具栏格式化回调 ——————————————————————————————

  const handleInsertHeading = useCallback((level: number) => {
    insertMarkdownToEditor(`${'#'.repeat(level)} 标题`);
  }, [insertMarkdownToEditor]);

  const handleInsertQuote = useCallback(() => {
    insertMarkdownToEditor('\n> 引用文本\n');
  }, [insertMarkdownToEditor]);

  const handleInsertList = useCallback((type: 'unordered' | 'ordered') => {
    if (type === 'unordered') {
      insertMarkdownToEditor('\n- 列表项\n');
    } else {
      insertMarkdownToEditor('\n1. 列表项\n');
    }
  }, [insertMarkdownToEditor]);

  const handleInsertLink = useCallback((url: string) => {
    insertMarkdownToEditor(`[链接](${url})`);
  }, [insertMarkdownToEditor]);

  const handleInsertCode = useCallback(() => {
    insertMarkdownToEditor('\n```\n代码块\n```\n');
  }, [insertMarkdownToEditor]);

  // —————————————————————————————— 渲染 ——————————————————————————————

  if (postLoading) {
    return (
      <div style={{ padding: '40px', textAlign: 'center', color: 'var(--md-on-surface-variant)', fontFamily: "'Plus Jakarta Sans', sans-serif" }}>
        {t('loading')}
      </div>
    );
  }

  if (postError) {
    return (
      <div style={{ padding: '40px', textAlign: 'center', fontFamily: "'Plus Jakarta Sans', sans-serif" }}>
        <h3>{t('loadFailed')}</h3>
        <p style={{ color: 'var(--md-on-surface-variant)' }}>{t('loadPostFailedHint')}</p>
      </div>
    );
  }

  return (
    <div className="document-editor document-editor-mobile" data-focus={focusMode}>
      <header className="document-top"><div className="document-toolbar">
        <div className="document-toolbar-start">
          <button type="button" className="studio-icon" aria-label={t('backToList')} onClick={() => navigate('/posts')}><IconArrowLeft /></button>
          <div className="document-identity">
            <span className="document-toolbar-title">{title.trim() || (isEdit ? t('editPostTitle') : t('createPostTitle'))}</span>
            <span className="document-state" role="status">
              {isAutoSaving ? t('saving') : lastSavedAt
                ? (lang === 'zh' ? '草稿已暂存' : 'Local draft saved')
                : t(status === 'published' ? 'publishedOption' : 'draftOption')}
            </span>
          </div>
        </div>
        <div className="document-toolbar-actions">
          <div className="document-mode-target" ref={setModeTarget} />
          <button type="button" className="studio-icon document-secondary-control" aria-label={t('previewLabel')} onClick={() => setShowPreviewSheet(true)}><IconEye /></button>
          <button type="button" className="studio-icon" aria-label={lang === 'zh' ? '专注' : 'Focus'}
            aria-pressed={focusMode} onClick={() => setFocusMode(value => !value)}>
            {focusMode ? <Minimize2 size={17} /> : <Maximize2 size={17} />}
          </button>
          <button type="button" className="studio-icon document-secondary-control" aria-label={propertiesLabel} aria-haspopup="dialog"
            aria-expanded={propertiesOpen} onClick={() => setPropertiesOpen(true)}><IconSettings /></button>
          <EditorSaveButton editor={editor} />
        </div>
      </div>
        <div className="document-ribbon" ref={setToolbarTarget} />
      </header>
      {draftRecovery && (
        <div className="document-draft-notice" role="status">
          <span>{format('draftRecoveryHint', { date: new Date(draftRecovery.savedAt).toLocaleString() })}</span>
          <div>
            <Button size="sm" onClick={recoverDraft}>{t('draftRecover')}</Button>
            <Button size="sm" variant="ghost" onClick={discardDraft}>{t('draftDiscard')}</Button>
          </div>
        </div>
      )}

      <div className="document-mobile-writing">
        {/* 内容类型切换（仅新建时） */}
        {!isEdit && (
          <div style={{
            display: 'inline-flex', gap: 0, marginBottom: 16,
            background: 'var(--md-surface-container)', padding: 3, borderRadius: 'var(--radius-full)',
          }}>
            <button
              onClick={() => setContentType('post')}
              style={{
                padding: '6px 16px', borderRadius: 'var(--radius-full)',
                border: 'none', cursor: 'pointer',
                fontSize: '12.5px', fontWeight: contentType === 'post' ? 600 : 400,
                background: contentType === 'post' ? 'var(--md-primary)' : 'transparent',
                color: contentType === 'post' ? 'var(--md-on-primary)' : 'var(--md-on-surface-variant)',
                transition: 'all var(--transition-fast)',
                display: 'flex', alignItems: 'center', gap: 5,
              }}
            >
              <IconFileText size={13} /> {t('postTab')}
            </button>
            <button
              onClick={() => setContentType('page')}
              style={{
                padding: '6px 16px', borderRadius: 'var(--radius-full)',
                border: 'none', cursor: 'pointer',
                fontSize: '12.5px', fontWeight: contentType === 'page' ? 600 : 400,
                background: contentType === 'page' ? 'var(--md-primary)' : 'transparent',
                color: contentType === 'page' ? 'var(--md-on-primary)' : 'var(--md-on-surface-variant)',
                transition: 'all var(--transition-fast)',
                display: 'flex', alignItems: 'center', gap: 5,
              }}
            >
              <IconPencil size={13} /> {t('pageTab')}
            </button>
          </div>
        )}

        {contentType === 'post' && !focusMode && <DocumentCover mediaId={editor.coverMediaId} onChange={editor.setCoverMediaId} />}
        <Input className="document-title-field" id="document-title"
            label={t('titleLabel')} placeholder={t('titlePlaceholder')}
          value={title} onChange={event => setTitle(event.target.value)} />

        {/* 自定义 HTML 上传（仅页面且自定义 HTML 模式） */}
        {contentType === 'page' && pageEditMode === 'custom_html' && (
          <>
          <HtmlSourceField editor={editor} />
          <div style={{
            border: '2px dashed var(--md-outline-variant)', borderRadius: 'var(--radius-lg)',
            padding: 24, textAlign: 'center',
            background: 'var(--md-surface-container-low)', marginBottom: 16,
          }}>
            <p style={{ fontSize: 14, fontWeight: 600, color: 'var(--md-on-surface)', marginBottom: 8 }}>
              {t('uploadCustomHtml')}
            </p>
            <input
              type="file"
              accept=".html,.htm,.zip"
              style={{ display: 'none' }}
              id="custom-html-upload-mobile"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) setCustomHtmlFile(f);
              }}
            />
            <Button
              variant="ghost"
              onClick={() => document.getElementById('custom-html-upload-mobile')?.click()}
            >
              {t('selectFile')}
            </Button>
            {customHtmlFile && (
              <div style={{
                marginTop: 8, padding: '6px 12px', borderRadius: 'var(--radius-sm)',
                background: 'var(--md-primary-container)',
                fontSize: 12, color: 'var(--md-on-primary-container)',
              }}>
                {format('selectedFile', { name: customHtmlFile.name, size: Math.ceil(customHtmlFile.size / 1024) })}
              </div>
            )}
            {post?.custom_html_path && !customHtmlFile && (
              <div style={{
                marginTop: 8, padding: '8px 14px', borderRadius: 'var(--radius-sm)',
                background: 'var(--md-surface-container)',
                fontSize: 12, color: 'var(--md-on-surface-variant)',
              }}>
                {format('currentPagePath', { path: post.custom_html_path })}
                <br />{t('reuploadOverrides')}
              </div>
            )}
          </div>
          </>
        )}

        {(contentType !== 'page' || pageEditMode === 'editor') && (
          <MarkdownEditor modeTarget={modeTarget} toolbarTarget={toolbarTarget} ref={editorRef} value={content} onChange={setContent} onHtmlChange={setContentHtml}
            document={contentType === 'post' ? contentDocument : undefined}
            onDocumentChange={contentType === 'post' ? setContentDocument : undefined} onModeChange={setEditorMode} />
        )}
      </div>
      {editorMode === 'source' && (contentType !== 'page' || pageEditMode === 'editor') && (
        <BottomToolbar expanded={toolbarExpanded} onToggleExpand={() => setToolbarExpanded(value => !value)}
          onInsertHeading={handleInsertHeading} onInsertQuote={handleInsertQuote}
          onInsertList={handleInsertList} onInsertLink={handleInsertLink} onInsertCode={handleInsertCode} />
      )}
      <footer className="document-mobile-status">
        <span>{format('wordCount', { count: wordCountInfo.chars.toString() })}</span>
        <span>{format('readTime', { minutes: wordCountInfo.readMinutes.toString() })}</span>
                  <span>{content.trim().split(/\n\s*\n/).filter(Boolean).length} {lang === 'zh' ? '段' : 'paragraphs'}</span>
      </footer>
      {propertiesOpen && (
        <DialogSurface className="document-property-sheet" labelledBy="mobile-document-properties"
          onClose={() => setPropertiesOpen(false)}>
          <div className="document-sheet-header">
            <h2 id="mobile-document-properties">{propertiesLabel}</h2>
            <button type="button" data-initial-focus className="studio-icon" aria-label={t('close')}
              onClick={() => setPropertiesOpen(false)}><IconX /></button>
          </div>
          <EditorProperties editor={editor} id={id} openRevisions={() => { setPropertiesOpen(false); setRevisionOpen(true); }} />
        </DialogSurface>
      )}

      {/* ==================== Preview Bottom Sheet ==================== */}
      {showPreviewSheet && (
        <PreviewSheet
          previewMode={previewMode}
          setPreviewMode={setPreviewMode}
          onClose={() => setShowPreviewSheet(false)}
          preview={preview}
        />
      )}

      {/* ==================== Modals ==================== */}
      <Modal
        open={!!renderModeChoice}
        onClose={() => { renderModeChoice?.resolve(null); }}
        title={t('choosePageMode')}
        width="480px"
        actions={
          <>
            <Button variant="ghost" onClick={() => { renderModeChoice?.resolve(null); }}>{t('cancel')}</Button>
          </>
        }
      >
        <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <p style={{ fontSize: 14, color: 'var(--md-on-surface-variant)', lineHeight: 1.6 }}>
            {t('choosePageModeDesc')}
          </p>
          <button
            onClick={() => { renderModeChoice?.resolve('editor'); }}
            style={{
              display: 'flex', alignItems: 'center', gap: 12,
              padding: '16px 18px', borderRadius: 'var(--radius-lg)',
              border: 'none', background: 'var(--md-surface-container-lowest)',
              cursor: 'pointer', transition: 'all var(--transition-normal)', textAlign: 'left' as const,
            }}
            onMouseEnter={e => { e.currentTarget.style.background = 'var(--md-primary-container)'; }}
            onMouseLeave={e => { e.currentTarget.style.background = 'var(--md-surface-container-lowest)'; }}
          >
            <div style={{
              width: 40, height: 40, borderRadius: 12,
              background: 'var(--md-primary-container)', display: 'flex',
              alignItems: 'center', justifyContent: 'center', flexShrink: 0,
            }}>
              <IconFileText size={20} style={{ color: 'var(--md-on-primary-container)' }} />
            </div>
            <div>
              <div style={{ fontSize: 14, fontWeight: 600, color: 'var(--md-on-surface)' }}>{t('useMarkdownEditor')}</div>
              <div style={{ fontSize: 12, color: 'var(--md-outline)', marginTop: 2 }}>{t('useMarkdownEditorDesc')}</div>
            </div>
          </button>
          <button
            onClick={() => { renderModeChoice?.resolve('custom_html'); }}
            style={{
              display: 'flex', alignItems: 'center', gap: 12,
              padding: '16px 18px', borderRadius: 'var(--radius-lg)',
              border: 'none', background: 'var(--md-surface-container-lowest)',
              cursor: 'pointer', transition: 'all var(--transition-normal)', textAlign: 'left' as const,
            }}
            onMouseEnter={e => { e.currentTarget.style.background = 'var(--md-secondary-container)'; }}
            onMouseLeave={e => { e.currentTarget.style.background = 'var(--md-surface-container-lowest)'; }}
          >
            <div style={{
              width: 40, height: 40, borderRadius: 12,
              background: 'var(--md-secondary-container)', display: 'flex',
              alignItems: 'center', justifyContent: 'center', flexShrink: 0,
            }}>
              <IconPencil size={20} style={{ color: 'var(--md-on-secondary-container)' }} />
            </div>
            <div>
              <div style={{ fontSize: 14, fontWeight: 600, color: 'var(--md-on-surface)' }}>{t('useCustomHtml')}</div>
              <div style={{ fontSize: 12, color: 'var(--md-outline)', marginTop: 2 }}>{t('useCustomHtmlDesc')}</div>
            </div>
          </button>
        </div>
      </Modal>

      {/* 版本历史 */}
      <RevisionPanel
        open={revisionOpen}
        onClose={() => setRevisionOpen(false)}
        postId={id ?? ''}
        onRestored={reloadRevision}
      />
    </div>
  );
}
