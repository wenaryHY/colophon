import { createServer } from 'node:http';
import { once } from 'node:events';
import { test, expect } from '../fixtures';

export function webhookAndRestore() {
  test('10. Deliver the article published event to a local Webhook receiver', async ({ page }) => {
    const received: { event?: string }[] = [];
    const receiver = createServer(async (request, response) => {
      let payload = '';
      for await (const chunk of request) payload += chunk;
      try {
        received.push(JSON.parse(payload));
        response.writeHead(204).end();
      } catch {
        response.writeHead(400).end();
      }
    });
    receiver.listen(0, '127.0.0.1');
    await once(receiver, 'listening');
    try {
      const address = receiver.address();
      if (!address || typeof address === 'string') throw new Error('Missing receiver port');
      const hook = await page.request.post('/api/v1/admin/webhooks', { data: {
        name: 'E2E publish hook', url: `http://127.0.0.1:${address.port}/published`,
        events: 'post.after_publish', max_retries: 0,
      } });
      expect(hook.ok()).toBe(true);
      const { data } = await hook.json();
      try {
        const published = await page.request.post('/api/v1/admin/posts', { data: {
          title: 'Publish event E2E', content_md: 'A new public article', status: 'published',
        } });
        expect(published.ok()).toBe(true);
        await expect.poll(() => received[0]?.event).toBe('post.after_publish');
        const original = page.viewportSize()!;
        try {
          await page.setViewportSize({width: 360, height: 800});
          await page.goto('/admin/webhooks');
          const row = page.locator('article').filter({hasText:'E2E publish hook'});
          await row.getByRole('button', {name:'投递记录'}).click();
          await expect(page.getByRole('dialog')).toContainText('HTTP 204');
          await page.keyboard.press('Escape');
          await row.getByRole('button', {name:'编辑 Webhook'}).click();
          await expect(page.getByRole('spinbutton')).toHaveValue('0');
          await page.getByRole('button', {name:'保存',exact:true}).click();
          await expect(page.getByRole('dialog')).toBeHidden();
          const stored = await page.request.get('/api/v1/admin/webhooks/' + data.id);
          expect((await stored.json()).data.max_retries).toBe(0);
          await row.getByRole('switch').click();
          await expect(row.getByRole('switch')).not.toBeChecked();
          await page.reload();
          await expect(row.getByRole('switch')).not.toBeChecked();
          expect(await page.locator('.studio-main').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
        } finally { await page.setViewportSize(original); }
      } finally {
        await page.request.delete(`/api/v1/admin/webhooks/${data.id}`);
      }
    } finally {
      await new Promise<void>((resolve, reject) => receiver.close(error => error ? reject(error) : resolve()));
    }
  });

  test('11. Restore a purged article from the local backup and render it again', async ({ page }) => {
    const created = await page.request.post('/api/v1/admin/posts', { data: {
      title: 'Restorable E2E article', slug: 'restorable-e2e', content_md: 'Restored from backup',
      status: 'published',
    } });
    expect(created.ok()).toBe(true);
    const { data: article } = await created.json();
    const backup = await page.request.post('/api/v1/admin/backup', { data: { provider: 'local' } });
    expect(backup.ok()).toBe(true);
    const { data } = await backup.json();

    expect((await page.request.delete(`/api/v1/admin/posts/${article.id}`)).ok()).toBe(true);
    expect((await page.request.delete(`/api/v1/admin/trash/post/${article.id}`)).ok()).toBe(true);
    expect((await page.request.get('/api/v1/posts/restorable-e2e')).status()).toBe(404);
    const restored = await page.request.post(`/api/v1/admin/backups/${data.id}/merge-restore`);
    expect(restored.ok(), await restored.text()).toBe(true);

    await page.goto('/posts/restorable-e2e');
    await expect(page.getByText('Restored from backup')).toBeVisible();
  });
}

export function fullRestore() {
  test('Full ZIP restore refreshes both the article and an already opened SQLite video', async ({page}) => {
    const api = '/api/v1/admin';
    const source = Buffer.alloc(256 * 1024);
    source.write('test-tail', source.length - 9);
    const upload = await page.request.post(api + '/media', {
      multipart: {file: {name: 'full-restore.mp4', mimeType: 'video/mp4', buffer: source}},
    });
    expect(upload.ok()).toBe(true);
    const {data: video} = await upload.json();
    const readTail = () => page.request.get(video.public_url, {headers: {Range: 'bytes=-9'}});
    expect((await readTail()).status()).toBe(206);
    const original = 'Before full restore';
    const created = await page.request.post(api + '/posts', {data: {title: original, content_md: 'video'}});
    expect(created.ok()).toBe(true);
    const path = api + '/posts/' + (await created.json()).data.id;
    const title = async () => (await (await page.request.get(path)).json()).data.title;
    const backup = await page.request.post(api + '/backup', {data: {provider: 'local'}});
    expect(backup.ok()).toBe(true);
    const zip = await page.request.get(api + '/backup/' + (await backup.json()).data.id);
    expect(zip.ok()).toBe(true);
    expect((await page.request.patch(path, {data: {title: 'Changed'}})).ok()).toBe(true);
    expect((await page.request.delete(api + '/media/' + video.id)).ok()).toBe(true);
    expect(await title()).toBe('Changed');
    expect((await readTail()).status()).toBe(404);

    const restore = await page.request.post(api + '/backup/restore', {
      multipart: {file: {name: 'backup.zip', mimeType: 'application/zip', buffer: await zip.body()}},
    });
    expect(restore.ok(), await restore.text()).toBe(true);
    const [name, tail] = await Promise.all([title(), readTail()]);
    expect(name).toBe(original);
    expect(tail.status()).toBe(206);
    expect(await tail.body()).toEqual(source.subarray(-9));
  });
}
