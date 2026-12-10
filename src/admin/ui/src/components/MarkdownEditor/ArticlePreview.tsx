import { useMutation } from '@tanstack/react-query';
import { apiClient, unwrapApiData } from '../../api/client';
import type { components } from '../../api/schema';
import { useI18n } from '../../i18n';
import { Button } from '../Button';

type ArticleDocument = components['schemas']['ArticleDocument'];

export function ArticlePreview({ document }: { document: ArticleDocument }) {
  const { lang } = useI18n();
  const title = lang === 'zh' ? '预览文章卡片' : 'Preview article cards';
  const preview = useMutation({
    mutationFn: async (body: ArticleDocument) => unwrapApiData(
      await apiClient.POST('/api/v1/admin/posts/document-preview', { body }),
    ),
  });
  return (
    <div style={{ marginBlock: 8 }}>
      <Button size="sm" variant="ghost" loading={preview.isPending} onClick={() => preview.mutate(document)}>
        {title}
      </Button>
      {preview.error && <p role="alert">{preview.error.message}</p>}
      {preview.data && (
        <iframe
          title={title}
          sandbox=""
          srcDoc={`<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src https: data:"><body>${preview.data.html}</body>`}
          style={{ width: '100%', minHeight: 180, border: '1px solid var(--md-outline-variant)', background: 'white' }}
        />
      )}
    </div>
  );
}
