import { useI18n } from '../i18n';
import type { usePostEditor } from '../hooks/usePostEditor';
import { Textarea } from './Textarea';

export function HtmlSourceField({ editor }: { editor: ReturnType<typeof usePostEditor> }) {
  const { lang } = useI18n();
  const zh = lang === 'zh';
  return (
    <section className="document-html-source">
      <Textarea id="page-html-source" label={zh ? 'HTML 源码' : 'HTML source'} rows={16}
        spellCheck={false} autoCapitalize="off" autoComplete="off"
        maxLength={500000} value={editor.customHtmlSource ?? ''}
        onChange={event => { editor.setCustomHtmlFile(null); editor.setCustomHtmlSource(event.target.value); }} />
      <p className="document-property-hint">{zh
        ? '输入完整 HTML。保存时使用现有的自定义页面渲染。含外部文件的页面也可选择 ZIP 上传。'
        : 'Enter a complete HTML document. Save to render it as a custom page, or upload a ZIP for a page with separate files.'}</p>
    </section>
  );
}
