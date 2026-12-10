import type { PropsWithChildren } from 'react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, renderHook, waitFor } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { usePostEditor } from '../hooks/usePostEditor';

vi.mock('../lib/api', () => ({
  API_PREFIX: '/api/v1',
  apiData: async (url: string) => url.includes('/admin/posts/')
    ? { id: 'post-1', title: 'Server title', content_md: 'Server body', status: 'draft' }
    : [],
}));
vi.mock('../i18n', () => ({ useI18n: () => ({ t: (key: string) => key }) }));
vi.mock('../contexts/ToastContext', () => ({ useToast: () => () => {} }));

const draft = {
  title: 'Draft title', content: 'Draft body', contentHtml: '', excerpt: '',
  categoryId: '', tagIds: [], savedAt: Date.now(),
};

function openEditor(id?: string) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const wrapper = ({ children }: PropsWithChildren) => (
    <MemoryRouter><QueryClientProvider client={client}>{children}</QueryClientProvider></MemoryRouter>
  );
  return { ...renderHook(() => usePostEditor(id), { wrapper }), client };
}

beforeEach(() => sessionStorage.clear());

it('keeps server content visible until the user restores the draft', async () => {
  sessionStorage.setItem('colophon-autosave-post-post-1', JSON.stringify(draft));
  const { result, client } = openEditor('post-1');
  await waitFor(() => expect(result.current.draftRecovery).toEqual(draft));
  expect(result.current.title).toBe('Server title');
  expect(result.current.content).toBe('Server body');
  act(() => result.current.recoverDraft());
  expect(result.current.title).toBe(draft.title);
  act(() => client.setQueryData(['post', 'post-1'], { id: 'post-1', title: 'Refetched' }));
  expect(result.current.title).toBe(draft.title);
});

it('prompts for a new post draft and deletes it only when discarded', async () => {
  const key = 'colophon-autosave-post-new';
  sessionStorage.setItem(key, JSON.stringify(draft));
  const { result } = openEditor();
  await waitFor(() => expect(result.current.draftRecovery).toEqual(draft));
  expect(result.current.title).toBe('');
  act(() => result.current.discardDraft());
  expect(result.current.draftRecovery).toBeNull();
  expect(sessionStorage.getItem(key)).toBeNull();
});
