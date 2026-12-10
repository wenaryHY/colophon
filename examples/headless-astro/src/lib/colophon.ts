const origin = new URL(import.meta.env.COLOPHON_URL || 'http://127.0.0.1:2000');

interface PostSummary {
  slug: string;
  title: string;
  excerpt: string | null;
  content_type: 'post' | 'page';
}

interface Post extends PostSummary {
  content_html: string;
}

interface PostPage {
  items: PostSummary[];
  pagination: { page: number; page_size: number; total: number };
}

async function request<T>(path: string): Promise<T> {
  const response = await fetch(new URL(path, origin));
  if (!response.ok) {
    throw new Error(`Colophon returned HTTP ${response.status} for ${path}`);
  }
  const result: { code: number; message: string; data: T } = await response.json();
  if (result.code !== 0) throw new Error(result.message);
  return result.data;
}

export async function listPosts(): Promise<PostSummary[]> {
  const posts: PostSummary[] = [];
  for (let page = 1; ; page++) {
    const result = await request<PostPage>(`/api/v1/posts?page=${page}&page_size=100`);
    posts.push(...result.items.filter(post => post.content_type === 'post'));
    const { page_size, total } = result.pagination;
    if (result.items.length === 0 || page * page_size >= total) return posts;
  }
}

export async function getPost(slug: string): Promise<Post> {
  const post = await request<Post>(`/api/v1/posts/${encodeURIComponent(slug)}`);
  return { ...post, content_html: post.content_html.replaceAll('src="/uploads/', `src="${origin.origin}/uploads/`) };
}
