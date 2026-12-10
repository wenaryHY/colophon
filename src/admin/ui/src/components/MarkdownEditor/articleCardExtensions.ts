import { Node, ReactNodeViewRenderer } from '@tiptap/react';
import { ARTICLE_CARDS, fields } from './articleCardFields';
import { ArticleCardView } from './ArticleCardView';

type CardKind = keyof typeof ARTICLE_CARDS;

export const articleCardExtensions = (Object.keys(ARTICLE_CARDS) as CardKind[]).map(name =>
  Node.create({
    name,
    group: 'block',
    atom: true,
    draggable: true,
    addAttributes() {
      const attributeNames = name === 'gallery' ? ['images'] : fields[name].map(([key]) => key);
      return Object.fromEntries(attributeNames.map(key => [key, {
        default: key === 'images' ? [] : '',
        rendered: false,
        parseHTML: (element: HTMLElement) => {
          try {
            return JSON.parse(element.dataset.cardAttrs ?? '{}')[key];
          } catch {
            return undefined;
          }
        },
      }]));
    },
    parseHTML() {
      return [{ tag: `div[data-article-card="${name}"]` }];
    },
    renderHTML({ node }) {
      return ['div', { 'data-article-card': name, 'data-card-attrs': JSON.stringify(node.attrs) }];
    },
    addNodeView() {
      return ReactNodeViewRenderer(ArticleCardView);
    },
  })
);
