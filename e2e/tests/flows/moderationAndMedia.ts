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

  test('Video uploads honor live site limits and support byte ranges', async ({ page }) => {
    const api = '/api/v1/admin';
    const settings = (await (await page.request.get(api + '/settings')).json()).data;
    const original = settings.find((s: { key: string }) => s.key === 'max_upload_size_mb').value;
    const setLimit = (mb: string) => page.request.patch(api + '/settings/batch', {
      data: { settings: { max_upload_size_mb: mb } },
    });
    const upload = (ext: string, size: number) => page.request.post(api + '/media', {
      multipart: { file: { name: 'clip.' + ext, mimeType: 'video/' + ext, buffer: Buffer.alloc(size, 7) } },
    });
    try {
      expect((await setLimit('0')).status()).toBe(400);
      expect((await setLimit('257')).status()).toBe(400);
      expect((await setLimit('3')).ok()).toBe(true);
      for (const ext of ['mp4', 'webm']) {
        const response = await upload(ext, 3 * 1024 * 1024);
        expect(response.ok()).toBe(true);
        const item = (await response.json()).data;
        expect(item.kind).toBe('video');
        expect(item.conversion_status).not.toBe('pending');
        const part = await page.request.get(item.public_url, { headers: { Range: 'bytes=10-15' } });
        expect(part.status()).toBe(206);
        expect(part.headers()['content-type']).toBe('video/' + ext);
        expect(await part.body()).toEqual(Buffer.alloc(6, 7));
        expect((await page.request.get(item.public_url, { headers: { Range: 'bytes=9999999-' } })).status()).toBe(416);
      }
      expect((await setLimit('1')).ok()).toBe(true);
      expect((await upload('mp4', 1024 * 1024 + 1)).status()).toBe(413);
    } finally {
      expect((await setLimit(original)).ok()).toBe(true);
    }
  });

  test('A recorded WebM plays in the library and on the published page', async ({page}) => {
    await page.goto('/admin/upload');
    const bytes = await page.evaluate(async () => {
      const canvas = document.createElement('canvas');
      const ctx = canvas.getContext('2d')!;
      const stream = canvas.captureStream(10);
      const recorder = new MediaRecorder(stream, {mimeType: 'video/webm;codecs=vp8'});
      const data = new Promise<Blob>(resolve => { recorder.ondataavailable = e => resolve(e.data); });
      recorder.start();
      for (const color of ['black', 'red', 'green']) {
        ctx.fillStyle = color;
        ctx.fillRect(0, 0, canvas.width, canvas.height);
        await new Promise(resolve => setTimeout(resolve, 150));
      }
      recorder.stop();
      const buffer = await (await data).arrayBuffer();
      stream.getTracks().forEach(track => track.stop());
      return Array.from(new Uint8Array(buffer));
    });
    const uploaded = page.waitForResponse(r => r.url().endsWith('/admin/media') && r.request().method() === 'POST');
    await page.locator('input[type=file]').setInputFiles({
      name: 'recorded.webm', mimeType: 'video/webm', buffer: Buffer.from(bytes),
    });
    const {data: item} = await (await uploaded).json();
    await page.locator('.media-preview[aria-label="recorded.webm"]').click();
    const checkVideo = async () => {
      const player = page.locator('video[controls]').first();
      await expect(player).toBeVisible();
      await player.evaluate(async (el: HTMLVideoElement) => { el.muted = true; await el.play(); });
      await expect.poll(() => player.evaluate((el: HTMLVideoElement) => el.currentTime)).toBeGreaterThan(0);
    };
    await checkVideo();
    const created = await page.request.post('/api/v1/admin/posts', {data: {
      title: 'Video playback', status: 'published',
      content_md: '<video src="' + item.public_url + '" controls playsinline preload="metadata"></video>',
    }});
    const {data: post} = await created.json();
    try {
      await page.goto('/posts/' + post.slug);
      await checkVideo();
    } finally {
      await page.request.delete('/api/v1/admin/posts/' + post.id);
    }
  });
}
