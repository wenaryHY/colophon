import { test, expect, TINY_PNG_BUFFER } from '../fixtures';

export function moderationAndMedia() {
  test('Mobile moderation keeps actions scoped and supports reversing a decision', async ({ page }) => {
    const viewport = page.viewportSize()!;
    try {
      await page.setViewportSize({ width: 360, height: 800 });
      await page.goto('/admin/comments');
      const row = page.locator('.comment-row').filter({ hasText: 'E2E automated comment verification' });
      await row.getByRole('checkbox').check();
      await page.getByRole('button', { name: '已拒绝', exact: true }).click();
      await expect(page.getByRole('button', { name: '批量删除' })).toBeHidden();
      await page.getByRole('button', { name: '全部', exact: true }).click();
      await row.getByRole('button', { name: '拒绝', exact: true }).click();
      await expect(row).toContainText('已拒绝');
      await page.getByRole('button', { name: '已拒绝', exact: true }).click();
      await row.getByRole('button', { name: '通过', exact: true }).click();
      await expect(row).toHaveCount(0);
      await page.getByRole('button', { name: '已通过', exact: true }).click();
      await expect(row).toBeVisible();
      expect(await page.locator('.studio-main').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    } finally { await page.setViewportSize(viewport); }
  });

  test('Media library supports mobile preview, search and selection', async ({ page }) => {
    const viewport = page.viewportSize()!;
    try {
      await page.setViewportSize({ width: 390, height: 844 });
      await page.goto('/admin/upload');
      const search = page.getByRole('searchbox');
      await search.fill('e2e-pixel');
      const tile = page.locator('.media-tile').filter({ hasText: 'e2e-pixel.png' }).first();
      await tile.locator('.media-preview').click();
      const dialog = page.getByRole('dialog');
      await expect(dialog.getByRole('img')).toBeVisible();
      await expect(dialog.getByRole('textbox')).toHaveValue('e2e-pixel.png');
      await page.keyboard.press('Escape');
      await tile.getByRole('checkbox').check();
      await page.getByRole('button', { name: '批量删除' }).click();
      await expect(dialog).toContainText('e2e-pixel.png');
      await page.keyboard.press('Escape');
      await search.fill('not-found-xyz');
      await expect(page.getByRole('button', { name: '批量删除' })).toBeHidden();
      await expect(page.getByText('暂无媒体文件')).toBeVisible();
      expect(await page.locator('.studio-main').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    } finally { await page.setViewportSize(viewport); }
  });

  test('Media categories retain assigned assets when renamed and support mobile navigation', async ({ page }) => {
    const viewport = page.viewportSize()!;
    try {
      await page.setViewportSize({ width: 390, height: 844 });
      await page.goto('/admin/media-categories');
      await page.getByRole('button', { name: '新建媒体分类' }).click();
      const dialog = page.getByRole('dialog');
      await dialog.locator('#category-name').fill('Studio media');
      await dialog.locator('#category-slug').fill('studio-media');
      await dialog.locator('#category-order').fill('12');
      await dialog.getByRole('button', { name: '保存' }).click();
      const row = page.locator('.media-category-row').filter({ hasText: 'Studio media' });
      await expect(row).toContainText('0 项资源');
      await page.goto('/admin/upload');
      const tile = page.locator('.media-tile').filter({ hasText: 'e2e-pixel.png' }).first();
      const saved = page.waitForResponse(r => r.request().method() === 'PATCH' && r.url().endsWith('/category'));
      await tile.getByRole('combobox').selectOption('studio-media');
      expect((await saved).ok()).toBe(true);
      await page.goto('/admin/media-categories');
      await page.getByRole('searchbox').fill('studio-media');
      await expect(row).toContainText('1 项资源');
      await row.getByTitle('编辑媒体分类').click();
      await dialog.locator('#category-slug').fill('studio-renamed');
      await dialog.getByRole('button', { name: '保存' }).click();
      await expect(dialog).toBeHidden();
      await page.getByRole('searchbox').fill('studio-renamed');
      await expect(row).toContainText('1 项资源');
      await row.getByRole('link', { name: '1 项资源' }).click();
      await expect(page).toHaveURL(/upload\?category=studio-renamed/);
      await expect(tile).toBeVisible();
      await page.goto('/admin/media-categories');
      await row.getByTitle('删除媒体分类').click();
      await expect(dialog).toContainText('1 项资源');
      await dialog.getByRole('button', { name: '删除', exact: true }).click();
      await expect(row).toHaveCount(0);
      await page.goto('/admin/upload?category=other');
      await expect(tile).toBeVisible();
    } finally { await page.setViewportSize(viewport); }
  });

  test('Editing a built-in media slug keeps automatic upload routing and deletion protection', async ({ page }) => {
    const path = '/api/v1/admin/media/categories/cat_image';
    const renamed = await page.request.patch(path, { data: { slug: 'pictures' } });
    expect(renamed.ok()).toBe(true);
    try {
      const asset = await page.request.post('/api/v1/admin/media', {
        multipart: { file: { name: 'routing.png', mimeType: 'image/png', buffer: TINY_PNG_BUFFER } },
      });
      expect((await asset.json()).data.category).toBe('pictures');
      expect((await page.request.delete(path)).status()).toBe(400);
    } finally {
      expect((await page.request.patch(path, { data: { slug: 'image' } })).ok()).toBe(true);
    }
  });
}
