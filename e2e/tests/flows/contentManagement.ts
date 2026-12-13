import { test, expect } from '../fixtures';

export function contentManagement() {
  test('Select an article cover and edit a standalone HTML page', async ({ page }) => {
    await page.goto('/admin/posts/new');
    await page.locator('#document-title').fill('Cover acceptance');
    await page.getByRole('button', { name: '宽幅纸张' }).click();
    await expect(page.locator('.document-editor')).toHaveAttribute('data-wide', 'true');
    await page.getByRole('button', { name: '专注', exact: true }).click();
    await expect(page.locator('nav')).toBeHidden();
    await page.keyboard.press('Escape');
    await expect(page.locator('nav')).toBeVisible();

    const body = page.locator('.cm-content');
    await body.pressSequentially('Cover body');
    await page.getByRole('button', { name: '撤销', exact: true }).click();
    await expect(body).not.toContainText('Cover body');
    await page.getByRole('button', { name: '重做', exact: true }).click();
    await expect(body).toContainText('Cover body');
    await expect(page.getByText('1 段', { exact: true })).toBeVisible();

    await page.getByRole('button', { name: '选择封面' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'e2e-pixel.png', exact: true }).click();
    await expect(page.locator('.document-cover-preview')).toBeVisible();
    await page.getByRole('combobox', { name: '状态' }).click();
    await page.getByRole('option', { name: '已发布' }).click();
    const created = page.waitForResponse(r => r.url().endsWith('/api/v1/admin/posts') && r.request().method() === 'POST');
    await page.getByRole('button', { name: '发布', exact: true }).click();
    const { data: article } = await (await created).json();
    expect(article.cover_media_id).toBeTruthy();
    await page.goto(`/posts/${article.slug}`);
    await expect(page.locator('img.article-cover')).toBeVisible();
    await page.goto(`/admin/posts/${article.id}/edit`);
    await page.getByRole('button', { name: '移除', exact: true }).click();
    const updated = page.waitForResponse(r => r.url().endsWith(`/api/v1/admin/posts/${article.id}`) && r.request().method() === 'PATCH');
    await page.getByRole('button', { name: '更新', exact: true }).click();
    expect((await (await updated).json()).data.cover_media_id).toBeNull();

    await page.goto('/admin/posts/new?type=page');
    await page.locator('#document-title').fill('Standalone HTML fixture');
    await page.getByRole('button', { name: '自定义 HTML', exact: true }).click();
    const html = '<!doctype html><html lang="en"><title>HTML fixture</title><h1>Inline HTML fixture</h1></html>';
    await page.getByRole('textbox', { name: 'HTML 源码' }).fill(html);
    await page.getByRole('combobox', { name: '状态' }).click();
    await page.getByRole('option', { name: '已发布' }).click();
    const saved = page.waitForResponse(r => r.url().endsWith('/api/v1/admin/posts') && r.request().method() === 'POST');
    await page.getByRole('button', { name: '发布', exact: true }).click();
    const { data: custom } = await (await saved).json();
    await page.goto(`/pages/${custom.slug}`);
    await expect(page.getByRole('heading', { name: 'Inline HTML fixture' })).toBeVisible();
    await page.goto(`/admin/posts/${custom.id}/edit`);
    const source = page.getByRole('textbox', { name: 'HTML 源码' });
    await expect(source).toHaveValue(html);
    await source.fill(html.replace('Inline HTML fixture', 'Updated HTML fixture'));
    await page.getByRole('button', { name: '更新', exact: true }).click();
    await expect(page).toHaveURL(/posts$/);
    await page.goto(`/pages/${custom.slug}`);
    await expect(page.getByRole('heading', { name: 'Updated HTML fixture' })).toBeVisible();
  });
  test('Content management stays usable on mobile and selections follow filters', async ({ page }) => {
    const category = await page.request.post('/api/v1/admin/categories', { data: { name: 'Editorial fixture', slug: 'editorial-fixture' } });
    expect(category.ok()).toBe(true);
    const tag = await page.request.post('/api/v1/admin/tags', { data: { name: 'Studio fixture', slug: 'studio-fixture' } });
    expect(tag.ok()).toBe(true);
    const viewport = page.viewportSize()!;
    try {
      await page.setViewportSize({ width: 390, height: 844 });
      await page.goto('/admin/dashboard');
      await page.getByRole('button', { name: '近 30 天' }).click();
      await expect(page.getByRole('button', { name: '近 30 天' })).toHaveAttribute('aria-pressed', 'true');
      await page.getByRole('button', { name: '近 90 天' }).click();
      await expect(page.locator('.dashboard-trend .bar')).toHaveCount(90);
      expect(await page.locator('.dashboard-trend').evaluate(chart => chart.scrollWidth <= chart.clientWidth)).toBe(true);
      await page.locator('a[href="/admin/posts?status=published"]').click();
      await expect(page.getByRole('combobox', { name: '状态' })).toHaveValue('published');
      const list = page.locator('.collection-rows');
      await list.getByRole('checkbox').first().check();
      await expect(page.getByRole('button', { name: '批量删除' })).toBeVisible();
      await page.getByRole('combobox', { name: '状态' }).selectOption('draft');
      await expect(page.getByRole('button', { name: '批量删除' })).toBeHidden();

      await page.goto('/admin/categories');
      const search = page.getByRole('searchbox', { name: '搜索分类' });
      await search.pressSequentially('Editorial');
      await expect(search).toBeFocused();
      const categoryRow = page.getByRole('listitem').filter({ hasText: 'Editorial fixture' });
      await categoryRow.getByRole('button', { name: '编辑分类' }).click();
      await expect(page.getByRole('dialog').locator('#taxonomy-name')).toHaveValue('Editorial fixture');
      await page.keyboard.press('Escape');
      await categoryRow.getByRole('checkbox').check();
      await search.fill('no-match');
      await expect(page.getByRole('button', { name: '批量删除' })).toBeHidden();

      await page.goto('/admin/tags');
      await page.getByRole('searchbox', { name: '搜索标签' }).fill('Studio fixture');
      await page.getByRole('checkbox', { name: 'Studio fixture' }).check();
      await page.getByRole('button', { name: '批量删除' }).click();
      await expect(page.getByRole('dialog')).toBeVisible();
      await page.keyboard.press('Escape');
      await expect(page.getByRole('checkbox', { name: 'Studio fixture' })).toBeChecked();
      expect(await page.locator('.studio-main').evaluate(main => main.scrollWidth <= main.clientWidth)).toBe(true);
    } finally {
      await page.setViewportSize(viewport);
    }
  });

  test('Full-site counts, runtime checks and category-scoped draft publishing', async ({ page }) => {
    const create = async (resource: string, data: Record<string, unknown>) => {
      const response = await page.request.post('/api/v1/admin/' + resource, { data });
      expect(response.ok()).toBe(true);
      return (await response.json()).data.id as string;
    };
    const category = await create('categories', { name: 'Batch category', slug: 'batch-category' });
    const tag = await create('tags', { name: 'Batch tag', slug: 'batch-tag' });
    const ids: string[] = [];
    for (const [index, status] of ['draft', 'published', 'draft'].entries()) {
      ids.push(await create('posts', { title: 'Batch article ' + index, slug: 'batch-article-' + index,
        category_id: category, tag_ids: [tag], content_md: 'Batch publication fixture', status }));
    }
    const viewport = page.viewportSize()!;
    try {
      await page.goto('/admin/dashboard');
      await expect(page.locator('.runtime-status')).toContainText('MiB');
      await expect(page.locator('.runtime-summary')).toContainText('服务正常');
      const before = (await (await page.request.get('/api/v1/admin/insights/overview')).json()).data;
      await page.goto('/admin/categories');
      await expect(page.locator('.collection-row').filter({ hasText: 'Batch category' }).locator('.taxonomy-total')).toContainText('3');
      await page.goto('/admin/tags');
      await expect(page.locator('.collection-tag').filter({ hasText: 'Batch tag' }).locator('.taxonomy-total')).toContainText('3');
      await page.goto('/admin/posts');
      await page.getByRole('combobox', { name: '按分类筛选' }).selectOption(category);
      await expect(page.locator('.collection-row')).toHaveCount(3);
      await page.getByRole('combobox', { name: '状态' }).selectOption('draft');
      await expect(page.locator('.collection-row')).toHaveCount(2);
      await page.getByRole('combobox', { name: '状态' }).selectOption('');
      await expect(page.locator('.collection-row')).toHaveCount(3);
      await page.setViewportSize({ width: 360, height: 800 });
      await page.getByRole('checkbox', { name: '全选' }).check();
      const publish = page.getByRole('button', { name: '批量发布' });
      await publish.click();
      await expect(page.getByRole('dialog')).toContainText('2 篇草稿');
      await page.keyboard.press('Escape');
      await page.route('**/admin/posts/' + ids[2], route => route.fulfill({
        status: 409, json: { code: 409, message: 'Fixture conflict' },
      }), { times: 1 });
      await publish.click();
      await page.getByRole('button', { name: '确认发布' }).click();
      await expect(page.locator('.collection-row input:checked')).toHaveCount(1);
      await expect(page.getByRole('checkbox', { name: 'Batch article 2' })).toBeChecked();
      await publish.click();
      await expect(page.getByRole('dialog')).toContainText('1 篇草稿');
      await page.getByRole('button', { name: '确认发布' }).click();
      await expect(page.locator('.collection-row').filter({ hasText: '已发布' })).toHaveCount(3);
      await expect(publish).toBeHidden();
      await page.goto('/admin/dashboard');
      await expect(page.locator('a[href="/admin/posts?status=published"] .stat-number')).toHaveText(String(before.published + 2));
      expect(await page.locator('.studio-main').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    } finally {
      await page.setViewportSize(viewport);
    }
  });
}
