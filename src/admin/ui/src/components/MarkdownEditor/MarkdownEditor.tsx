import { useCallback, useEffect, useImperativeHandle, useRef, useState, type Ref } from 'react';
import { createPortal } from 'react-dom';
import { Undo2, Redo2, ImagePlus } from 'lucide-react';
import { undo, redo } from '@codemirror/commands';
import type { EditorView } from '@codemirror/view';
import { CodeMirrorPanel } from './CodeMirrorPanel';
import { TiptapPanel } from './TiptapPanel';
import { MediaPicker } from '../MediaPicker';
import { ArticlePreview } from './ArticlePreview';
import { useI18n } from '../../i18n';
import type { components } from '../../api/schema';

// 尝试从 Markdown 模板文本中提取对称包裹标记（如 **text** → { start: '**', end: '**' }）
function guessMarker(template: string): { start: string; end: string } | null {
  const patterns: [string, string][] = [
    ['**', '**'], ['__', '__'], ['*', '*'], ['_', '_'],
    ['~~', '~~'], ['==', '=='], ['`', '`'], ['```', '```'],
  ];
  for (const [start, end] of patterns) {
    if (template.startsWith(start) && template.endsWith(end) && template.length >= start.length + end.length) {
      return { start, end };
    }
  }
  return null;
}

export type EditorMode = 'source' | 'wysiwyg';

export interface MarkdownEditorHandle {
  insertMarkdown: (text: string) => void;
  undo?: () => void;
  redo?: () => void;
}

interface Props {
  ref?: Ref<MarkdownEditorHandle>;
  value: string;
  onChange: (value: string) => void;
  onHtmlChange?: (html: string) => void;
  document?: components['schemas']['ArticleDocument'];
  onDocumentChange?: (document: components['schemas']['ArticleDocument'] | undefined) => void;
  /** 编辑器模式变化回调，用于父组件感知当前模式 */
  onModeChange?: (mode: EditorMode) => void;
  /** 是否显示顶部源码/可视化 Tab 栏，默认 true */
  showTabBar?: boolean;
  modeTarget?: HTMLElement | null;
  toolbarTarget?: HTMLElement | null;
  /** 从外部控制的模式。设置此 prop 时，切换按钮仍然可用，但初始值由 prop 决定。变化时 MarkdownEditor 会跟随切换。 */
  forcedMode?: EditorMode;
}

export function MarkdownEditor({ ref, value, onChange, onHtmlChange, document, onDocumentChange, onModeChange, showTabBar = true, forcedMode, modeTarget, toolbarTarget }: Props) {
  const { t } = useI18n();
  const [requestedMode, setMode] = useState<EditorMode>(forcedMode || (document ? 'wysiwyg' : 'source'));
  const mode = document ? 'wysiwyg' : requestedMode;
  useEffect(() => { onModeChange?.(mode); }, [mode, onModeChange]);
  const [mediaOpen, setMediaOpen] = useState(false);
  const visualRef = useRef<MarkdownEditorHandle>(null);
  const cmViewRef = useRef<EditorView | null>(null);

  // 当外部 forcedMode 变化时，跟进切换
  const [previousForcedMode, setPreviousForcedMode] = useState(forcedMode);
  if (forcedMode !== previousForcedMode) {
    setPreviousForcedMode(forcedMode);
    if (forcedMode) setMode(forcedMode);
  }

  const handleModeChange = useCallback((newMode: EditorMode) => {
    setMode(newMode);
  }, []);

  const handleChange = useCallback((newValue: string) => {
    onChange(newValue);
  }, [onChange]);

  const handleEditorReady = useCallback((view: EditorView | null) => {
    cmViewRef.current = view;
  }, []);

  const insertMarkdown = useCallback((text: string) => {
    if (mode === 'wysiwyg') {
      visualRef.current?.insertMarkdown(text);
      return;
    }
    const v = cmViewRef.current;
    if (!v) return;
    const selection = v.state.selection.main;
    const hasSelection = selection.from !== selection.to;

    if (hasSelection) {
      const selectedText = v.state.sliceDoc(selection.from, selection.to);
      const marker = guessMarker(text);
      const isMediaOrLink = /^!?\[/.test(text.trim());
      if (marker) {
        // 对称标记（如 **粗体文本**）→ 包裹选中内容
        const wrapped = marker.start + selectedText + marker.end;
        v.dispatch({
          changes: { from: selection.from, to: selection.to, insert: wrapped },
          selection: { anchor: selection.from + wrapped.length },
        });
      } else if (isMediaOrLink) {
        v.dispatch({
          changes: { from: selection.from, to: selection.to, insert: text },
          selection: { anchor: selection.from + text.length },
        });
      } else {
        // 非对称格式（如 > 引用、# 标题）→ 在选中行前插入
        const line = v.state.doc.lineAt(selection.from);
        v.dispatch({
          changes: { from: line.from, insert: text },
          selection: { anchor: line.from + text.length },
        });
      }
    } else {
      // 无选中 → 插入模板文本（保持现有行为）
      const pos = selection.head;
      v.dispatch({
        changes: { from: pos, insert: text },
        selection: { anchor: pos + text.length },
      });
    }
    v.focus();
  }, [mode]);

  useImperativeHandle(ref, () => ({ insertMarkdown }), [insertMarkdown]);
  useEffect(() => {
    // The standalone upload screen can also target a mounted editor.
    window.colophonInsertMarkdown = insertMarkdown;
    return () => {
      if (window.colophonInsertMarkdown === insertMarkdown) {
        delete window.colophonInsertMarkdown;
      }
    };
  }, [insertMarkdown]);

  function changeHistory(command: 'undo' | 'redo') {
    if (mode === 'wysiwyg') {
      visualRef.current?.[command]?.();
    } else if (cmViewRef.current) {
      (command === 'undo' ? undo : redo)(cmViewRef.current);
      cmViewRef.current.focus();
    }
  }

  const modes = (
    <div className="document-mode-bar">
        <TabButton active={mode === 'source'} disabled={!!document} onClick={() => handleModeChange('source')}>
          <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            <polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/>
          </svg>
          {t('sourceCode')}
        </TabButton>
        <TabButton active={mode === 'wysiwyg'} onClick={() => handleModeChange('wysiwyg')}>
          <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            <path d="M12 20h9"/><path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/>
          </svg>
          {t('visual')}
        </TabButton>

    </div>
  );
  const actions = (
    <div className="document-ribbon-actions">
      <button type="button" className="document-history-button" onClick={() => changeHistory('undo')}
        title={t('editorUndo')} aria-label={t('editorUndo')}><Undo2 size={16} /></button>
      <button type="button" className="document-history-button" onClick={() => changeHistory('redo')}
        title={t('editorRedo')} aria-label={t('editorRedo')}><Redo2 size={16} /></button>
      <button type="button" className="document-history-button" onClick={() => setMediaOpen(true)}
        title={t('mediaLibrary')} aria-label={t('mediaLibrary')}><ImagePlus size={16} /></button>
    </div>
  );

  return (
    <div className="studio-markdown">
      {showTabBar && (modeTarget ? createPortal(modes, modeTarget) : modes)}
      {showTabBar && (toolbarTarget ? createPortal(actions, toolbarTarget) : actions)}
      {/* Editor Panels */}
      <div style={{ flex: 1, overflow: 'hidden', minHeight: '320px' }}>
        {mode === 'source' ? (
          <CodeMirrorPanel value={value} onChange={handleChange} onEditorReady={handleEditorReady} />
        ) : (
          <TiptapPanel toolbarTarget={toolbarTarget} ref={visualRef} value={value} onChange={handleChange} onHtmlChange={onHtmlChange}
            document={document} onDocumentChange={onDocumentChange} />
        )}
      </div>

      {document && <ArticlePreview document={document} />}
      <MediaPicker onInsert={text => { requestAnimationFrame(() => insertMarkdown(text)); }} open={mediaOpen} onClose={() => setMediaOpen(false)} />
    </div>
  );
}

function TabButton({ active, disabled, onClick, children }: { active: boolean; disabled?: boolean; onClick: () => void; children: React.ReactNode }) {
  return (
    <button
      type="button"
      className="document-mode-button"
      aria-pressed={active}
      disabled={disabled}
      onClick={onClick}
    >
      {children}
    </button>
  );
}
