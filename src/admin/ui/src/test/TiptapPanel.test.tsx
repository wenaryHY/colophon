import { describe, expect, it, vi } from 'vitest';
import { render, screen, act } from '@testing-library/react';
import { createRef } from 'react';
import { TiptapPanel } from '../components/MarkdownEditor/TiptapPanel';
import type { MarkdownEditorHandle } from '../components/MarkdownEditor/MarkdownEditor';

vi.mock('../i18n', () => ({
  useI18n: () => ({
    t: (key: string) => key,
    lang: 'en',
  }),
}));

describe('TiptapPanel with @tiptap/markdown', () => {
  it('inserts video and reopens the serialized Markdown as a video node', () => {
    const ref = createRef<MarkdownEditorHandle>();
    const change = vi.fn();
    const first = render(<TiptapPanel ref={ref} value="" onChange={change} />);
    act(() => ref.current?.insertMarkdown('\n\n<video src="/uploads/demo.webm" controls playsinline preload="metadata"></video>\n\n'));
    expect(first.container.querySelector('video')).toHaveAttribute('controls');
    const markdown = change.mock.calls.at(-1)?.[0];
    expect(markdown).toContain('<video src="/uploads/demo.webm"');
    first.unmount();
    const second = render(<TiptapPanel value={markdown} onChange={change} />);
    expect(second.container.querySelector('video')).toHaveAttribute('src', '/uploads/demo.webm');
  });

  it('renders initial markdown and round-trips markdown updates', () => {
    const onChange = vi.fn();
    const editorRef = createRef<MarkdownEditorHandle>();
    const { rerender } = render(
      <TiptapPanel
        ref={editorRef}
        value={'# Hello World\n\nParagraph with **bold** text.'}
        onChange={onChange}
      />
    );

    const textbox = screen.getByRole('textbox');
    expect(textbox.querySelector('h1')).toHaveTextContent('Hello World');
    expect(textbox.querySelector('strong')).toHaveTextContent('bold');

    // External markdown update syncs without firing onChange loop
    rerender(<TiptapPanel ref={editorRef} value={'## Updated\n\n- [x] Done item'} onChange={onChange} />);
    expect(textbox.querySelector('h2')).toHaveTextContent('Updated');
    expect(textbox.querySelector('ul[data-type="taskList"]')).not.toBeNull();
    expect(onChange).not.toHaveBeenCalled();

    // Inserting through this editor instance triggers onChange with serialized markdown.
    act(() => {
      editorRef.current?.insertMarkdown('\n\nInserted **item**');
    });
    expect(onChange).toHaveBeenCalled();
    const latestMarkdown = onChange.mock.calls.at(-1)?.[0] as string;
    expect(latestMarkdown).toContain('Updated');
    expect(latestMarkdown).toContain('**item**');
  });
});
