import { Maximize2, Minimize2, PanelLeftClose, PanelLeftOpen, PanelRightClose, PanelRightOpen } from 'lucide-react';
import { usePostEditor } from '../hooks/usePostEditor';
import { useState, useEffect, useRef } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import { EditorProperties } from '../components/EditorProperties';
import { DocumentCover } from '../components/DocumentCover';
import { HtmlSourceField } from '../components/HtmlSourceField';
import { EditorSaveButton } from '../components/EditorSaveButton';
import { Button } from '../components/Button';
import { Input } from '../components/Input';
import { Modal } from '../components/Modal';
import { MarkdownEditor } from '../components/MarkdownEditor';
import { RevisionPanel } from '../components/RevisionPanel';
import {
  IconFileText, IconPlus, IconPencil, IconArrowLeft, IconEye, IconX
} from '../components/Icons';
import { useI18n } from '../i18n';
import { usePreview } from '../preview';



/** 统计字数和阅读时间 */
function countWords(text: string): { chars: number; readMinutes: number } {
  // 中文字符数
  const cjk = (text.match(/[\u4e00-\u9fff\u3400-\u4dbf]/g) || []).length;
  // 英文单词数（按空格分割非空项）
  const withoutCjk = text.replace(/[\u4e00-\u9fff\u3400-\u4dbf]/g, ' ');
  const enWords = withoutCjk.split(/\s+/).filter(Boolean).length;
  const total = cjk + enWords;
  return { chars: total, readMinutes: total === 0 ? 0 : Math.ceil(total / 300) };
}

export default function PostEditor() {
  const { id } = useParams<{ id: string }>();
  return <DesktopPostEditor key={id ?? 'new'} id={id} />;
}

function DesktopPostEditor({ id }: { id?: string }) {
  const navigate = useNavigate();
  const { t, format, lang } = useI18n();
  const editor = usePostEditor(id);
  const { isEdit, post, title, setTitle, content, setContent, setContentHtml,
    contentDocument, setContentDocument, status, contentType, setContentType,
    pageEditMode, customHtmlFile, setCustomHtmlFile, renderModeChoice,
    draftRecovery, recoverDraft, discardDraft, isAutoSaving, lastSavedAt,
    reloadRevision, postLoading, postError } = editor;
  const propertiesLabel = lang === 'zh' ? '文档属性' : 'Document properties';
  const [propertiesOpen, setPropertiesOpen] = useState(true);
  const [navigationOpen, setNavigationOpen] = useState(true);
  const propertiesToggle = useRef<HTMLButtonElement>(null);
  const navigationLabel = lang === 'zh' ? '后台导航' : 'Admin navigation';
  const [focusMode, setFocusMode] = useState(false);
  const [modeTarget, setModeTarget] = useState<HTMLDivElement | null>(null);
  const [toolbarTarget, setToolbarTarget] = useState<HTMLDivElement | null>(null);
  const [widePaper, setWidePaper] = useState(false);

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

  // 预览上下文
  const { registerScene, unregisterScene, refresh, openInNewTab } = usePreview();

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
        // 页面自定义HTML模式：Markdown编辑器被隐藏，content为空串会导致后端校验失败
        // 此时提供一个提示文本作为预览内容
        if (!previewContent && contentType === 'page' && pageEditModeRef.current === 'custom_html') {
          previewContent = '# 自定义HTML页面预览\n\n当前页面使用自定义HTML模式渲染，预览功能暂不支持自定义HTML。';
        }
        return {
          content: previewContent,
          content_type: contentType,
        };
      },
      // 主题预览参数，使用默认主题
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

  // 渲染模式选择弹窗

  if (postLoading) {
    return (
      <div style={{ padding: '40px', textAlign: 'center', color: 'var(--md-on-surface-variant)' }}>
        {t('loading')}
      </div>
    );
  }

  if (postError) {
    return (
      <div style={{ padding: '40px', textAlign: 'center' }}>
        <h3>{t('loadFailed')}</h3>
        <p style={{ color: 'var(--md-on-surface-variant)' }}>{t('loadPostFailedHint')}</p>
      </div>
    );
  }

  return (
    <div className="document-editor document-editor-desktop" data-focus={focusMode} data-navigation={navigationOpen} data-wide={widePaper}>
      <header className="document-top"><div className="document-toolbar">
        <div className="document-toolbar-start">
          <button type="button" className="studio-icon" aria-label={t('backToList')} onClick={() => navigate('/posts')}>
            <IconArrowLeft />
          </button>
          <button type="button" className="studio-icon" aria-label={navigationLabel} title={navigationLabel}
            aria-expanded={navigationOpen && !focusMode} aria-controls="admin-desktop-navigation" disabled={focusMode}
            onClick={() => setNavigationOpen(value => !value)}>
            {navigationOpen ? <PanelLeftClose size={18} /> : <PanelLeftOpen size={18} />}
          </button>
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
          <button type="button" className="document-view-button" aria-pressed={widePaper}
            onClick={() => setWidePaper(value => !value)}>{lang === 'zh' ? '宽幅纸张' : 'Wide paper'}</button>
          <button type="button" className="studio-icon" aria-pressed={focusMode}
            aria-label={lang === 'zh' ? '专注' : 'Focus'} title={lang === 'zh' ? '专注' : 'Focus'}
            onClick={() => setFocusMode(value => !value)}>{focusMode ? <Minimize2 size={18} /> : <Maximize2 size={18} />}</button>
          <Button variant="ghost" onClick={() => openInNewTab()}><IconEye /> {t('previewLabel')}</Button>
          <button type="button" ref={propertiesToggle} className="studio-icon" aria-label={propertiesLabel} title={propertiesLabel}
            disabled={focusMode} aria-expanded={propertiesOpen && !focusMode} aria-controls="desktop-document-properties"
            onClick={() => setPropertiesOpen(value => !value)}>
            {propertiesOpen ? <PanelRightClose size={18} /> : <PanelRightOpen size={18} />}
          </button>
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
      <div className="document-workspace" data-properties={propertiesOpen && !focusMode}>
        {/* 左侧：标题 + 编辑器 */}
        <div className="document-paper">
          {!isEdit && (
            <div className="document-segment">
              <button type="button" aria-pressed={contentType === 'post'} onClick={() => setContentType('post')}>{t('postTab')}</button>
              <button type="button" aria-pressed={contentType === 'page'} onClick={() => setContentType('page')}>{t('pageTab')}</button>
            </div>
          )}
          {contentType === 'post' && !focusMode && <DocumentCover mediaId={editor.coverMediaId} onChange={editor.setCoverMediaId} />}
          <Input
            className="document-title-field"
            id="document-title"
            label={t('titleLabel')}
            placeholder={t('titlePlaceholder')}
            value={title}
            onChange={(e) => setTitle(e.target.value)}
          />

          {contentType !== 'page' || pageEditMode === 'editor' ? (
            <>
              <div className="studio-editor-body">
                <div className="studio-editor-content">
                  <MarkdownEditor modeTarget={modeTarget} toolbarTarget={toolbarTarget} value={content} onChange={setContent} onHtmlChange={setContentHtml}
                    document={contentType === 'post' ? contentDocument : undefined}
                    onDocumentChange={contentType === 'post' ? setContentDocument : undefined} />
                </div>
                {/* 字数统计 + 阅读时间 */}
                <div style={{
                  display: 'flex', alignItems: 'center', justifyContent: 'space-between',
                  padding: '4px 0', fontSize: '12px', color: 'var(--md-on-surface-variant)',
                  flexShrink: 0,
                }}>
                  <span>{format('wordCount', { count: wordCountInfo.chars.toString() })}</span>
                  <span>{format('readTime', { minutes: wordCountInfo.readMinutes.toString() })}</span>
                  <span>{content.trim().split(/\n\s*\n/).filter(Boolean).length} {lang === 'zh' ? '段' : 'paragraphs'}</span>
                </div>
              </div>
            </>
          ) : (
            <>
            <HtmlSourceField editor={editor} />
            <div style={{
              border: '2px dashed var(--md-outline-variant)', borderRadius: 'var(--radius-lg)',
              padding: '40px 24px', textAlign: 'center',
              background: 'var(--md-surface-container-low)',
            }}>
              <div style={{
                width: '52px', height: '52px', margin: '0 auto 14px',
                borderRadius: '14px', background: 'var(--md-surface-container)',
                display: 'flex', alignItems: 'center', justifyContent: 'center',
              }}>
                <IconPlus size={24} style={{ color: 'var(--md-outline)' }} />
              </div>
              <p style={{ fontSize: '14px', fontWeight: 600, color: 'var(--md-on-surface)', marginBottom: '6px' }}>
                {t('uploadCustomHtml')}
              </p>
              <p style={{ fontSize: '12.5px', color: 'var(--md-on-surface-variant)', marginBottom: '6px' }}>
                {t('uploadCustomHtmlDesc')}
              </p>
              <p style={{ fontSize: '11.5px', color: 'var(--md-outline)', marginBottom: '8px', lineHeight: 1.5 }}>
                {t('uploadCustomHtmlHint')}
              </p>
              <p style={{ fontSize: '11.5px', color: 'var(--md-error)', marginBottom: '16px', lineHeight: 1.6 }}>
                {t('uploadCustomHtmlWarning')}
              </p>
              <input
                type="file"
                accept=".html,.htm,.zip"
                style={{ display: 'none' }}
                id="custom-html-upload-editor"
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  if (f) setCustomHtmlFile(f);
                }}
              />
              <Button
                variant="ghost"
                onClick={() => document.getElementById('custom-html-upload-editor')?.click()}
              >
                {t('selectFile')}
              </Button>
              {customHtmlFile && (
                <div style={{
                  marginTop: '12px', padding: '8px 14px', borderRadius: 'var(--radius-sm)',
                  background: 'var(--md-primary-container)',
                  fontSize: '12.5px', color: 'var(--md-on-primary-container)', fontWeight: 600,
                }}>
                  {format('selectedFile', { name: customHtmlFile.name, size: Math.ceil(customHtmlFile.size / 1024) })}
                </div>
              )}
              {post?.custom_html_path && !customHtmlFile && (
                <div style={{
                  marginTop: '12px', padding: '8px 14px', borderRadius: 'var(--radius-sm)',
                  background: 'var(--md-surface-container)',
                  fontSize: '12px', color: 'var(--md-on-surface-variant)',
                }}>
                  {format('currentPagePath', { path: post.custom_html_path })}
                  <br />{t('reuploadOverrides')}
                </div>
              )}
            </div>
            </>
          )}
        </div>

        <aside id="desktop-document-properties" className="document-properties" hidden={!propertiesOpen || focusMode} aria-label={propertiesLabel}>
          <div className="document-properties-header">
            <h2>{propertiesLabel}</h2>
            <button type="button" className="studio-icon" aria-label={t('close')} onClick={() => {
              setPropertiesOpen(false);
              propertiesToggle.current?.focus({ preventScroll: true });
            }}><IconX size={16} /></button>
          </div>
          <EditorProperties editor={editor} id={id} openRevisions={() => setRevisionOpen(true)} />
        </aside>
      </div>

      {/* 渲染模式选择弹窗 */}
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
        <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
          <p style={{ fontSize: '14px', color: 'var(--md-on-surface-variant)', lineHeight: 1.6 }}>
            {t('choosePageModeDesc')}
          </p>
          <button
            onClick={() => { renderModeChoice?.resolve('editor'); }}
            style={{
              display: 'flex', alignItems: 'center', gap: '12px',
              padding: '16px 18px', borderRadius: 'var(--radius-lg)',
              border: 'none',
              background: 'var(--md-surface-container-lowest)', cursor: 'pointer',
              transition: 'all var(--transition-normal)', textAlign: 'left',
            }}
            onMouseEnter={e => { e.currentTarget.style.background = 'var(--md-primary-container)'; }}
            onMouseLeave={e => { e.currentTarget.style.background = 'var(--md-surface-container-lowest)'; }}
          >
            <div style={{
              width: '40px', height: '40px', borderRadius: '12px',
              background: 'var(--md-primary-container)', display: 'flex',
              alignItems: 'center', justifyContent: 'center', flexShrink: 0,
            }}>
              <IconFileText size={20} style={{ color: 'var(--md-on-primary-container)' }} />
            </div>
            <div>
              <div style={{ fontSize: '14px', fontWeight: 600, color: 'var(--md-on-surface)' }}>{t('useMarkdownEditor')}</div>
              <div style={{ fontSize: '12px', color: 'var(--md-outline)', marginTop: '2px' }}>{t('useMarkdownEditorDesc')}</div>
            </div>
          </button>
          <button
            onClick={() => { renderModeChoice?.resolve('custom_html'); }}
            style={{
              display: 'flex', alignItems: 'center', gap: '12px',
              padding: '16px 18px', borderRadius: 'var(--radius-lg)',
              border: 'none',
              background: 'var(--md-surface-container-lowest)', cursor: 'pointer',
              transition: 'all var(--transition-normal)', textAlign: 'left',
            }}
            onMouseEnter={e => { e.currentTarget.style.background = 'var(--md-secondary-container)'; }}
            onMouseLeave={e => { e.currentTarget.style.background = 'var(--md-surface-container-lowest)'; }}
          >
            <div style={{
              width: '40px', height: '40px', borderRadius: '12px',
              background: 'var(--md-secondary-container)', display: 'flex',
              alignItems: 'center', justifyContent: 'center', flexShrink: 0,
            }}>
              <IconPencil size={20} style={{ color: 'var(--md-on-secondary-container)' }} />
            </div>
            <div>
              <div style={{ fontSize: '14px', fontWeight: 600, color: 'var(--md-on-surface)' }}>{t('useCustomHtml')}</div>
              <div style={{ fontSize: '12px', color: 'var(--md-outline)', marginTop: '2px' }}>{t('useCustomHtmlDesc')}</div>
            </div>
          </button>
        </div>
      </Modal>

      <RevisionPanel
        open={revisionOpen}
        onClose={() => setRevisionOpen(false)}
        postId={id ?? ''}
        onRestored={reloadRevision}
      />
    </div>
  );
}
