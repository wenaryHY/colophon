import { test, expect } from '../fixtures';

export function sections() {
  test('7. Preview and publish an ordered homepage section layout', async ({ page }) => {
    await page.goto('/admin/themes');
    await page.getByRole('button', { name: '首页区块' }).click();
    await page.getByLabel('启用首页区块布局').check();
    await page.getByLabel('添加区块').selectOption('hero');
    await page.getByRole('group', { name: 'Hero' }).getByLabel('Heading').fill('Section welcome');
    await page.getByLabel('添加区块').selectOption('cta');
    const cta = page.getByRole('group', { name: 'Call to action' });
    await cta.getByLabel('Heading').fill('Section action');
    await cta.getByLabel('Link label').fill('Read more');
    await cta.getByLabel('Link URL').fill('/posts');
    await cta.getByRole('button', { name: '上移' }).click();

    const preview = page.frameLocator('iframe[title="首页区块实时预览"]');
    await expect(preview.getByRole('heading')).toHaveText(['Section action', 'Section welcome']);
    const saved = page.waitForResponse(res =>
      res.url().endsWith('/api/v1/admin/layouts/home') && res.request().method() === 'PUT'
    );
    await page.getByRole('button', { name: '保存', exact: true }).click();
    expect((await saved).ok()).toBe(true);

    await page.goto('/');
    await expect(page.locator('main.home-sections').getByRole('heading')).toHaveText([
      'Section action', 'Section welcome',
    ]);
    await expect(page.getByRole('link', { name: 'Read more' })).toHaveAttribute('href', '/posts');
  });

  test('8. Publish page sections and switch back to the original Markdown', async ({ page }) => {
    const created = await page.request.post('/api/v1/admin/posts', {
      data: {
        title: 'Layout test page', slug: 'layout-test-page', content_md: 'Original Markdown body',
        content_type: 'page', status: 'published', visibility: 'public',
      },
    });
    expect(created.ok()).toBe(true);
    const { data } = await created.json();
    const endpoint = `/api/v1/admin/layouts/pages/${data.id}`;
    await page.goto(`/admin/themes/page-layout/${data.id}`);
    await page.getByLabel('启用页面区块布局').check();
    await page.getByLabel('添加区块').selectOption('hero');
    await page.getByRole('group', { name: 'Hero' }).getByLabel('Heading').fill('Published page hero');
    await expect(page.frameLocator('iframe[title="页面区块实时预览"]').getByRole('heading')).toHaveText('Published page hero');

    const saved = page.waitForResponse(res => res.url().endsWith(endpoint) && res.request().method() === 'PUT');
    await page.getByRole('button', { name: '保存', exact: true }).click();
    expect((await saved).ok()).toBe(true);
    await page.goto('/pages/layout-test-page');
    await expect(page.getByRole('heading', { name: 'Published page hero' })).toBeVisible();
    await expect(page.getByText('Original Markdown body')).toHaveCount(0);

    const existing = await page.request.get(endpoint);
    const { data: { layout } } = await existing.json();
    const disabled = await page.request.put(endpoint, { data: { ...layout, enabled: false } });
    expect(disabled.ok()).toBe(true);
    await page.reload();
    await expect(page.getByText('Original Markdown body')).toBeVisible();
  });

  test('9. Save an article card, reopen the editor, and verify server-rendered HTML', async ({ page }) => {
    await page.goto('/admin/posts/new');
    await page.getByPlaceholder('请输入文章标题...', { exact: true }).fill('Article card E2E');
    await page.getByRole('button', { name: '可视化', exact: true }).click();
    await page.getByLabel('插入卡片').selectOption('callout');
    const articleEditor = page.getByRole('textbox', { name: '文章正文编辑器', exact: true });
    await articleEditor.getByRole('textbox', { name: '标题', exact: true }).fill('Test card');
    await page.getByRole('textbox', { name: '正文', exact: true }).fill('Stored Tiptap document');
    await page.getByRole('button', { name: '预览文章卡片' }).click();
    await expect(page.frameLocator('iframe[title="预览文章卡片"]').locator('aside.article-callout'))
      .toContainText('Stored Tiptap document');
    const saved = page.waitForResponse(res =>
      res.url().endsWith('/api/v1/admin/posts') && res.request().method() === 'POST'
    );
    await page.getByRole('button', { name: '保存', exact: true }).click();
    const response = await saved;
    expect(response.ok()).toBe(true);
    const { data } = await response.json();
    expect(data.content_document.version).toBe(1);
    await page.goto(`/admin/posts/${data.id}/edit`);
    await expect(page.getByRole('textbox', { name: '正文', exact: true })).toHaveValue('Stored Tiptap document');

    const published = await page.request.patch(`/api/v1/admin/posts/${data.id}`, { data: { status: 'published' } });
    expect(published.ok()).toBe(true);
    await page.goto(`/posts/${data.slug}`);
    await expect(page.locator('aside.article-callout')).toContainText('Stored Tiptap document');
  });
}
