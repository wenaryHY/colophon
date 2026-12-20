import { setTimeout as delay } from 'node:timers/promises';
import { checkSubscription } from './subscription';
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
        const size = 3 * 1024 * 1024;
        const head = await page.request.head(item.public_url);
        expect(head.status()).toBe(200);
        expect(head.headers()['content-length']).toBe(String(size));
        expect(head.headers()['accept-ranges']).toBe('bytes');
        const part = await page.request.get(item.public_url, { headers: { Range: 'bytes=10-15' } });
        expect(part.status()).toBe(206);
        expect(part.headers()['content-type']).toBe('video/' + ext);
        expect(await part.body()).toEqual(Buffer.alloc(6, 7));
        expect(part.headers()['content-length']).toBe('6');
        expect(part.headers()['content-range']).toBe(`bytes 10-15/${size}`);
        const [suffix, open, pastEnd, stale] = await Promise.all([
          page.request.get(item.public_url, { headers: { Range: 'bytes=-23' } }),
          page.request.get(item.public_url, { headers: { Range: `bytes=${size - 150000}-` } }),
          page.request.get(item.public_url, { headers: { Range: `bytes=${size}-` } }),
          page.request.get(item.public_url, { headers: { Range: 'bytes=1-8', 'If-Range': '"old"' } }),
        ]);
        expect(suffix.status()).toBe(206);
        expect(suffix.headers()['content-range']).toBe(`bytes ${size - 23}-${size - 1}/${size}`);
        expect(await suffix.body()).toEqual(Buffer.alloc(23, 7));
        expect(open.status()).toBe(206);
        expect((await open.body()).equals(Buffer.alloc(150000, 7))).toBe(true);
        expect(pastEnd.status()).toBe(416);
        expect(pastEnd.headers()['content-range']).toBe(`bytes */${size}`);
        expect(stale.status()).toBe(200);
        expect(stale.headers()['content-range']).toBeUndefined();
        expect((await stale.body()).length).toBe(size);
      }
      expect((await setLimit('1')).ok()).toBe(true);
      expect((await upload('mp4', 1024 * 1024 + 1)).status()).toBe(413);
    } finally {
      expect((await setLimit(original)).ok()).toBe(true);
    }
  });

  test('A recorded WebM plays in the library and via the Atom subscription', async ({page}) => {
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
    const media = await page.request.post('/api/v1/admin/media', {
      multipart: {file: {name: 'feed.png', mimeType: 'image/png', buffer: TINY_PNG_BUFFER}},
    });
    const image = (await media.json()).data.public_url;
    const title = '读者来信 & 图片 <视频>';
    const excerpt = '中文摘要 & 终端 <测试>';
    const created = await page.request.post('/api/v1/admin/posts', {data: {
      title, excerpt, slug: 'feed-a&b', status: 'published',
      content_md: '![订阅配图](' + image + ')\n\n<video src="' + item.public_url + '" controls playsinline preload="metadata"></video>',
    }});
    const {data: post} = await created.json();
    const siteTitle = async (site_title: string) => {
      const res = await page.request.patch('/api/v1/admin/settings/batch', {data:{settings:{site_title}}});
      expect(res.ok()).toBe(true);
    };
    try {
      await siteTitle('订阅 & Colophon');
      await checkSubscription(page,post.slug,title,excerpt);
      await checkVideo();
    } finally {
      await siteTitle('E2E Test Site');
      await page.request.delete('/api/v1/admin/posts/' + post.id);
    }
  });

  test('Media policy isolates SVG and untrusted downloads, with explicit opt-in on mobile', async ({page}) => {
    const api = '/api/v1/admin';
    const viewport = page.viewportSize()!;
    const initial = (await (await page.request.get(api + '/settings')).json()).data;
    const saved = Object.fromEntries(initial
      .filter((item: {key: string}) => ['media_allowed_types', 'media_allow_all'].includes(item.key))
      .map((item: {key:string, value:string}) => [item.key, item.value]));
    const upload = async (name: string, mimeType: string, text: string) => {
      // Share the normal 10 requests/s quota with settings fetches and the next serial flow.
      await delay(400);
      return page.request.post(api + '/media', {
        multipart: {file: {name, mimeType, buffer: Buffer.from(text)}},
      });
    };
    const save = async () => {
      const response = page.waitForResponse(r => r.url().endsWith('/settings/batch'));
      await page.getByRole('button',{name:'保存更改'}).click();
      expect((await response).ok()).toBe(true);
      await expect(page.getByRole('button',{name:'保存更改'})).toBeDisabled();
    };
    const icon = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M0 0 L1 1"/></svg>';
    const unsafe = '<svg onload="bad()"><script>bad()</script><foreignObject><div>bad</div></foreignObject><rect width="7" onclick="bad()"/><a href="javascript:bad()"/></svg>';
    const fetchAsset = async (name:string, mime:string, text:string) => {
      const uploaded = await upload(name,mime,text);
      expect(uploaded.status(), name).toBe(200);
      const item = (await uploaded.json()).data;
      expect(item.conversion_status).not.toBe('pending');
      const response = await page.request.get(item.public_url, {headers:{Accept:'image/webp,*/*'}});
      expect(response.status()).toBe(200);
      expect(response.headers()['content-security-policy']).toBe('sandbox');
      expect(response.headers()['x-content-type-options']).toBe('nosniff');
      return response;
    };
    try {
      expect(saved.media_allow_all).toBe('false');
      expect((await upload('default.svg','image/svg+xml',icon)).status()).toBe(400);
      expect((await upload('default.zip','application/zip','test')).status()).toBe(400);
      await page.setViewportSize({width:390,height:844});
      await page.goto('/admin/settings');
      await page.locator('.pref-nav button').filter({hasText:/^媒体$/}).click();
      await page.getByRole('checkbox',{name:'SVG', exact:true}).check();
      await page.getByRole('checkbox',{name:'PDF', exact:true}).check();
      await page.getByRole('checkbox',{name:'PNG', exact:true}).uncheck();
      await save();
      expect((await upload('off.png','image/png','data')).status()).toBe(400);
      const clean = await fetchAsset('icon.svg','image/svg+xml',icon);
      expect(clean.headers()['content-type']).toContain('image/svg+xml');
      expect(await clean.text()).toContain('<path');
      const sanitized = await (await fetchAsset('dirty.SVG','image/svg+xml',unsafe)).text();
      expect(sanitized).toContain('<rect');
      expect(sanitized).not.toMatch(/script|onload|onclick|foreignObject|javascript:|bad/i);
      expect((await fetchAsset('a.pdf','application/pdf','%PDF')).headers()['content-disposition']).toBe('attachment');
      const all = page.getByRole('checkbox',{name:'允许全部文件类型'});
      await all.click();
      await expect(page.getByRole('dialog')).toContainText('高风险');
      await page.keyboard.press('Escape');
      await expect(all).not.toBeChecked();
      await all.click();
      await page.getByRole('button',{name:'确认允许全部类型'}).click();
      await expect(all).toBeChecked();
      await save();
      for (const ext of ['html','htm','js','mjs','xml','unknown']) {
        const data = '<script>bad()</script>';
        const response = await fetchAsset('untrusted.'+ext,'text/html',data);
        expect(response.headers()['content-disposition']).toBe('attachment');
        expect(response.headers()['content-type']).toContain('application/octet-stream');
        expect(await response.text()).toBe(data);
      }
      expect(await (await fetchAsset('open.svg','image/svg+xml',unsafe)).text()).not.toContain('bad');
    } finally {
      await page.setViewportSize(viewport);
      expect((await page.request.patch(api+'/settings/batch',{data:{settings:saved}})).ok()).toBe(true);
    }
  });
}
