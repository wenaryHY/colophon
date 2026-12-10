import { describe, expect, it, vi } from 'vitest';
import { render, screen, act } from '@testing-library/react';
import { TiptapPanel } from '../components/MarkdownEditor/TiptapPanel';

vi.mock('../i18n', () => ({
  useI18n: () => ({
    t: (key: string) => key,
    lang: 'en',
  }),
}));

describe('TiptapPanel with @tiptap/markdown', () => {
  it('renders initial markdown and round-trips markdown updates', () => {
    const onChange = vi.fn();
    const { rerender } = render(
      <TiptapPanel
        value={'# Hello World\n\nParagraph with **bold** text.'}
        onChange={onChange}
      />
    );

    const textbox = screen.getByRole('textbox');
    expect(textbox.querySelector('h1')).toHaveTextContent('Hello World');
    expect(textbox.querySelector('strong')).toHaveTextContent('bold');

    // External markdown update syncs without firing onChange loop
    rerender(<TiptapPanel value={'## Updated\n\n- [x] Done item'} onChange={onChange} />);
    expect(textbox.querySelector('h2')).toHaveTextContent('Updated');
    expect(textbox.querySelector('ul[data-type="taskList"]')).not.toBeNull();
    expect(onChange).not.toHaveBeenCalled();

    // Inserting markdown via global helper triggers onChange with serialized markdown
    act(() => {
      window.colophonInsertMarkdown?.('\n\nInserted **item**');
    });
    expect(onChange).toHaveBeenCalled();
    const latestMarkdown = onChange.mock.calls.at(-1)?.[0] as string;
    expect(latestMarkdown).toContain('Updated');
    expect(latestMarkdown).toContain('**item**');
  });
});
