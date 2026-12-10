export const ARTICLE_CARDS = {
  callout: ['Callout', '提示框'],
  gallery: ['Gallery', '图集'],
  columns: ['Two columns', '双栏'],
  actionButton: ['Button', '按钮'],
  articleCard: ['Article card', '文章卡片'],
} as const;

type CardKind = keyof typeof ARTICLE_CARDS;
export const fields: Record<Exclude<CardKind, 'gallery'>, readonly [string, string, string][]> = {
  callout: [['title', 'Title', '标题'], ['text', 'Text', '正文']],
  columns: [['left', 'Left column', '左栏'], ['right', 'Right column', '右栏']],
  actionButton: [['label', 'Button label', '按钮文字'], ['href', 'URL', '链接']],
  articleCard: [['title', 'Article title', '文章标题'], ['href', 'Article path', '文章路径'], ['description', 'Description', '摘要']],
};

export function isArticleCard(name: string): name is CardKind {
  return Object.hasOwn(ARTICLE_CARDS, name);
}
