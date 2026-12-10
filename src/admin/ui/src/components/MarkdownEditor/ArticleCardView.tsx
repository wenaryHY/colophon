import { NodeViewWrapper, type NodeViewProps } from '@tiptap/react';
import { useI18n } from '../../i18n';
import { ARTICLE_CARDS, fields, isArticleCard } from './articleCardFields';

function galleryText(images: unknown): string {
  if (!Array.isArray(images)) return '';
  return images.map((image: { src?: string; alt?: string }) =>
    image.alt ? `${image.src ?? ''} | ${image.alt}` : image.src ?? ''
  ).join('\n');
}

function parseGallery(lines: string): { src: string; alt: string }[] {
  return lines.split('\n').flatMap(line => {
    const [src, alt = ''] = line.split('|', 2).map(part => part.trim());
    return src ? [{ src, alt }] : [];
  });
}

export function ArticleCardView({ node, updateAttributes, deleteNode }: NodeViewProps) {
  const { lang } = useI18n();
  const kind = node.type.name;
  const zh = lang === 'zh';
  if (!isArticleCard(kind)) return null;
  return (
    <NodeViewWrapper
      contentEditable={false}
      style={{ border: '1px solid var(--md-outline-variant)', padding: 12, marginBlock: 12, borderRadius: 8 }}
    >
      <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8 }}>
        <strong>{ARTICLE_CARDS[kind][zh ? 1 : 0]}</strong>
        <button type="button" onClick={deleteNode}>{zh ? '移除卡片' : 'Remove card'}</button>
      </div>
      {kind === 'gallery' ? (
        <GalleryField images={node.attrs.images} onChange={images => updateAttributes({ images })} />
      ) : (
        <div style={{ display: 'grid', gap: 8, gridTemplateColumns: kind === 'columns' ? 'repeat(2, minmax(0, 1fr))' : undefined }}>
          {fields[kind].map(([name, en, cn]) => (
            <label key={name} style={{ display: 'grid' }}>
              {zh ? cn : en}
              <textarea
                rows={['text', 'left', 'right', 'description'].includes(name) ? 3 : 1}
                value={String(node.attrs[name] ?? '')}
                onChange={event => updateAttributes({ [name]: event.target.value })}
              />
            </label>
          ))}
        </div>
      )}
    </NodeViewWrapper>
  );
}

function GalleryField({ images, onChange }: { images: unknown; onChange: (images: ReturnType<typeof parseGallery>) => void }) {
  const { lang } = useI18n();
  return (
    <label style={{ display: 'grid' }}>
      {lang === 'zh' ? '每行一张图片，格式为 URL | 替代文本' : 'One image per line as URL | alternative text'}
      <textarea
        key={galleryText(images)}
        rows={4}
        defaultValue={galleryText(images)}
        onBlur={event => onChange(parseGallery(event.target.value))}
      />
    </label>
  );
}
