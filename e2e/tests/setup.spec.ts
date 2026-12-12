import { test, expect, type BrowserContext, type Page } from '@playwright/test';
import { createServer } from 'node:http';
import { once } from 'node:events';

const TINY_PNG_BUFFER = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==',
  'base64',
);

test.describe.serial('Colophon Full Acceptance Flow', () => {
  let context: BrowserContext;
  let page: Page;
  let pageErrors: string[] = [];
  let serverErrors: string[] = [];
  let postSlug = '';

  test.beforeAll(async ({ browser }) => {
    context = await browser.newContext({ locale: 'zh-CN' });
    page = await context.newPage();
    page.on('pageerror', (err) => {
      pageErrors.push(err.message);
    });
    page.on('response', (res) => {
      if (res.status() >= 500) {
        serverErrors.push(`${res.status()} ${res.url()}`);
      }
    });
  });

  test.afterEach(() => {
    expect(pageErrors, 'Uncaught page errors detected').toEqual([]);
    expect(serverErrors, 'HTTP 5xx responses detected').toEqual([]);
    pageErrors = [];
    serverErrors = [];
  });

  test.afterAll(async () => {
    await context?.close();
  });

  test('1. Complete setup wizard and enter admin', async () => {
    await page.goto('/setup');
    const mark = await page.request.get('/static/logo-icon.svg');
    expect(mark.ok()).toBe(true);
    expect(await mark.text()).toContain('40,4 40,20 56,20');
    await expect(page.getByText('完成首次安装')).toBeVisible();

    await page.fill('input[placeholder="Colophon"]', 'E2E Test Site');
    await page.fill('input[placeholder="http://localhost:2000"]', 'http://127.0.0.1:2002');
    await page.fill('input[placeholder="admin"]', 'e2e_admin');
    await page.fill('input[placeholder="admin@example.com"]', 'admin@example.com');
    await page.fill('input[placeholder="******"]', 'password123');

    await page.click('button[type="submit"]');

    await expect(page.getByRole('heading', { name: '安装完成' })).toBeVisible({ timeout: 15_000 });
    await page.getByRole('button', { name: '立即进入后台' }).click();

    await expect(page).toHaveURL(/\/admin/);
    await expect(page.locator('nav').getByRole('button', { name: '文章', exact: true })).toBeVisible({ timeout: 15_000 });
  });

  test('2. Logout and log back in cleanly', async () => {
    await page.click('button:has-text("退出登录")');
    await expect(page.getByRole('button', { name: '登 录' })).toBeVisible({ timeout: 10_000 });

    const form = page.locator('form');
    await form.locator('input[type="text"]').fill('e2e_admin');
    await form.locator('input[type="password"]').fill('password123');
    await form.locator('button[type="submit"]').click();

    await expect(page.locator('nav').getByRole('button', { name: '文章', exact: true })).toBeVisible({ timeout: 15_000 });
  });

  test('Studio navigation works by keyboard and on a narrow screen', async () => {
    const quick = page.getByRole('button', { name: '快速跳转', exact: true });
    await quick.focus();
    await page.keyboard.press('Control+k');
    const dialog = page.getByRole('dialog', { name: '快速跳转' });
    const input = dialog.getByRole('textbox');
    await expect(input).toBeFocused();
    await input.pressSequentially('不存在');
    await expect(dialog.getByRole('status')).toHaveText('没有匹配的页面');
    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
    await expect(quick).toBeFocused();

    await quick.click();
    await input.fill('文章');
    await input.press('Enter');
    await expect(page).toHaveURL(/\/admin\/posts$/);
    const search = page.getByRole('searchbox', { name: '搜索内容' });
    await search.pressSequentially('search-test');
    await expect(page.getByText('没有匹配的内容')).toBeVisible();
    await expect(search).toBeFocused();
    await expect(search).toHaveValue('search-test');

    const original = page.viewportSize();
    await page.setViewportSize({ width: 390, height: 844 });
    try {
      const open = page.getByRole('button', { name: '打开导航' });
      await open.click();
      const drawer = page.getByRole('dialog', { name: '后台导航' });
      await expect(drawer.getByRole('button', { name: '关闭', exact: true })).toBeFocused();
      await page.keyboard.press('Escape');
      await expect(drawer).toBeHidden();
      await expect(open).toBeFocused();
      await open.click();
      await drawer.getByRole('button', { name: '仪表盘', exact: true }).click();
      await expect(page).toHaveURL(/\/admin\/dashboard$/);
      await expect(drawer).toBeHidden();
      await expect(page.getByRole('banner').getByRole('link', { name: '新建文章' })).toBeVisible();
    } finally {
      if (original) await page.setViewportSize(original);
    }
  });

  test('3. Create post, test CodeMirror <-> Tiptap Markdown round-trip, publish and record revisions', async () => {
    await page.locator('nav').getByRole('button', { name: '文章', exact: true }).click();
    await page.getByRole('button', { name: '新建文章' }).click();

    await expect(page.locator('input[placeholder="请输入文章标题..."]')).toBeVisible();
    await page.fill('input[placeholder="请输入文章标题..."]', 'My First E2E Post');

    const cmContent = page.locator('.cm-content');
    await expect(cmContent).toBeVisible();
    await cmContent.click();
    await page.keyboard.type('## E2E Heading\n\nHello **Colophon** E2E content.');

    // Switch to Tiptap WYSIWYG and confirm rendered heading + strong text
    await page.getByRole('button', { name: '可视化', exact: true }).click();
    await expect(page.locator('.ProseMirror h2')).toContainText('E2E Heading');
    await expect(page.locator('.ProseMirror strong')).toContainText('Colophon');

    // Switch back to CodeMirror source and verify Markdown round-trip
    await page.getByRole('button', { name: '源码', exact: true }).click();
    await expect(page.locator('.cm-content')).toContainText('E2E Heading');
    await expect(page.locator('.cm-content')).toContainText('Colophon');

    // Set publish status to "已发布" via Radix Select
    await page.locator('button[role="combobox"]').first().click();
    await page.getByRole('option', { name: '已发布' }).click();

    await page.getByRole('button', { name: '发布', exact: true }).click();
    await expect(page).toHaveURL(/\/admin\/posts$/, { timeout: 15_000 });
    await expect(page.getByRole('button', { name: 'My First E2E Post' })).toBeVisible({ timeout: 10_000 });

    // Edit once more to produce a revision record in post_revisions
    await page.getByRole('button', { name: 'My First E2E Post' }).click();
    const editCm = page.locator('.cm-content');
    await expect(editCm).toContainText('E2E Heading');
    await editCm.click();
    await page.keyboard.press('Control+End');
    await page.keyboard.type('\n\nSecond revision paragraph.');

    await page.getByRole('button', { name: '更新', exact: true }).click();
    await expect(page).toHaveURL(/\/admin\/posts$/, { timeout: 15_000 });

    await page.getByRole('button', { name: 'My First E2E Post' }).click();
    await page.getByRole('button', { name: '版本历史' }).click();
    await expect(page.getByText('第 1 版')).toBeVisible({ timeout: 10_000 });
    await page.keyboard.press('Escape');
  });

  test('4. Upload media through Admin UI and verify /uploads static serving', async () => {
    await page.goto('/admin/upload');
    await expect(page.locator('input[type="file"]')).toBeAttached();

    const uploadResponsePromise = page.waitForResponse(
      (res) => res.url().includes('/api/v1/admin/media') && res.request().method() === 'POST',
    );
    await page.locator('input[type="file"]').setInputFiles({
      name: 'e2e-pixel.png',
      mimeType: 'image/png',
      buffer: TINY_PNG_BUFFER,
    });
    const uploadResponse = await uploadResponsePromise;
    expect(uploadResponse.status()).toBe(200);

    const listRes = await page.request.get('/api/v1/admin/media');
    expect(listRes.status()).toBe(200);
    const listJson = await listRes.json();
    expect(listJson.data.items.length).toBeGreaterThanOrEqual(1);

    const mediaUrl: string = listJson.data.items[0].public_url;
    expect(mediaUrl).toContain('/uploads/');
    const assetRes = await page.request.get(mediaUrl);
    expect(assetRes.status()).toBe(200);
    expect((await assetRes.body()).byteLength).toBeGreaterThan(0);
  });

  test('Document properties preserve the editor and a mobile draft can be recovered', async () => {
    await page.goto('/admin/posts/new');
    const title = page.getByRole('textbox', { name: '标题', exact: true });
    await title.fill('Editor interaction fixture');
    const body = page.locator('.cm-content');
    await body.fill('Start end');
    const bodyElement = await body.elementHandle();
    const paper = page.locator('.document-paper');
    const paperWidth = () => paper.evaluate(element => element.getBoundingClientRect().width);
    const left = page.getByRole('button', { name: '后台导航', exact: true });
    const bothOpen = await paperWidth();
    await left.click();
    await expect(page.locator('#admin-desktop-navigation')).toBeHidden();
    expect(await paperWidth()).toBeGreaterThan(bothOpen);
    await expect(page.getByRole('complementary', { name: '文档属性' })).toBeVisible();
    const properties = page.getByRole('button', { name: '文档属性', exact: true });
    const panel = page.getByRole('complementary', { name: '文档属性' });
    await properties.click();
    await expect(panel).toBeHidden();
    const desktopSize = page.viewportSize()!;
    const bothClosed = await paperWidth();
    await page.setViewportSize({ width: desktopSize.width + 320, height: desktopSize.height });
    expect(await paperWidth()).toBeGreaterThan(bothClosed);
    await page.setViewportSize(desktopSize);
    await left.click();
    await expect(page.locator('#admin-desktop-navigation')).toBeVisible();
    await expect(panel).toBeHidden();
    await properties.click();
    await expect(panel.getByLabel('摘要', { exact: true })).toBeVisible();
    expect(await body.evaluate((element, original) => element === original, bodyElement)).toBe(true);
    await body.press('Home');
    await body.press('ArrowRight');
    await body.press('ArrowRight');
    await page.locator('.studio-main').getByRole('button', { name: '媒体库', exact: true }).click();
    const media = page.getByRole('dialog');
    await media.getByRole('button', { name: 'e2e-pixel.png', exact: true }).click();
    await expect(body).toContainText(/^St.*e2e-pixel\.png.*art end$/s);
    await expect(body).toBeFocused();
    await expect(page.getByRole('status').filter({ hasText: '草稿已暂存' })).toBeVisible();

    const original = page.viewportSize();
    await page.setViewportSize({ width: 390, height: 844 });
    try {
      await page.reload();
      await expect(page.getByText('检测到未保存的草稿', { exact: false })).toBeVisible();
      await expect(title).toHaveValue('');
      await page.getByRole('button', { name: '恢复', exact: true }).click();
      await expect(title).toHaveValue('Editor interaction fixture');
      const sheetButton = page.getByRole('button', { name: '文档属性', exact: true });
      await sheetButton.click();
      const sheet = page.getByRole('dialog', { name: '文档属性' });
      await expect(sheet.getByLabel('链接别名', { exact: true })).toBeVisible();
      await sheet.getByRole('combobox', { name: '状态', exact: true }).click();
      await page.getByRole('option', { name: '草稿', exact: true }).click();
      await page.keyboard.press('Escape');
      await expect(sheet).toBeHidden();
      await expect(sheetButton).toBeFocused();
      await expect(title).toHaveValue('Editor interaction fixture');
      expect(await page.locator('.document-mobile-writing').evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true);
      await page.reload();
      await page.getByRole('button', { name: '丢弃', exact: true }).click();
      await expect(title).toHaveValue('');
    } finally {
      if (original) await page.setViewportSize(original);
    }
  });

  test('5. Verify blog storefront SSR, FTS5 search, SEO endpoints, and comment moderation', async () => {
    await page.goto('/');
    await expect(page.locator('body')).toContainText('E2E Test Site');
    await expect(page.locator('a:has-text("My First E2E Post")').first()).toBeVisible();

    await page.locator('a:has-text("My First E2E Post")').first().click();
    await expect(page).toHaveURL(/\/posts\/.+/);
    const match = page.url().match(/\/posts\/([^/?#]+)/);
    expect(match).not.toBeNull();
    postSlug = decodeURIComponent(match![1]);

    await expect(page.locator('body')).toContainText('E2E Heading');
    await expect(page.locator('body')).toContainText('Second revision paragraph.');

    await page.goto('/search?keyword=Colophon');
    await expect(page.locator('body')).toContainText('My First E2E Post');

    for (const endpoint of ['/rss.xml', '/sitemap.xml', '/robots.txt']) {
      const res = await page.request.get(endpoint);
      expect(res.status(), `${endpoint} should return 200`).toBe(200);
    }

    const commentText = 'E2E automated comment verification';
    const commentRes = await page.request.post(`/api/v1/posts/${encodeURIComponent(postSlug)}/comments`, {
      data: { content: commentText },
    });
    expect(commentRes.status()).toBe(200);
    const commentJson = await commentRes.json();
    expect(commentJson.code).toBe(0);

    await page.goto('/admin/comments');
    await expect(page.getByText(commentText)).toBeVisible({ timeout: 10_000 });
  });

  test('6. Verify backup creation, secondary admin pages, and Swagger/OpenAPI endpoints', async () => {
    await page.goto('/admin/backups');
    const createResPromise = page.waitForResponse(
      (res) => res.url().includes('/api/v1/admin/backup') && res.request().method() === 'POST',
    );
    await page.getByRole('button', { name: '创建备份' }).click();
    const createRes = await createResPromise;
    expect(createRes.status()).toBe(200);

    const listRes = await page.request.get('/api/v1/admin/backup/list');
    expect(listRes.status()).toBe(200);
    const listJson = await listRes.json();
    expect(listJson.data.length).toBeGreaterThanOrEqual(1);

    for (const route of [
      '/admin/plugins',
      '/admin/webhooks',
      '/admin/api-keys',
      '/admin/themes',
      '/admin/settings',
    ]) {
      await page.goto(route);
      await expect(page.locator('#root')).toBeVisible();
    }

    const openapiRes = await page.request.get('/api-docs/openapi.json');
    expect(openapiRes.status()).toBe(200);
    const openapiJson = await openapiRes.json();
    expect(openapiJson.paths).toBeTruthy();

    const docsRes = await page.request.get('/api/docs/');
    expect(docsRes.status()).toBe(200);
  });

  test('7. Preview and publish an ordered homepage section layout', async () => {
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

  test('8. Publish page sections and switch back to the original Markdown', async () => {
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

  test('9. Save an article card, reopen the editor, and verify server-rendered HTML', async () => {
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

  test('10. Deliver the article published event to a local Webhook receiver', async () => {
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

  test('11. Restore a purged article from the local backup and render it again', async () => {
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
  test('Select an article cover and edit a standalone HTML page', async () => {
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
  test('Content management stays usable on mobile and selections follow filters', async () => {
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

  test('Full-site counts, runtime checks and category-scoped draft publishing', async () => {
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

  test('Mobile moderation keeps actions scoped and supports reversing a decision', async () => {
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

  test('Media library supports mobile preview, search and selection', async () => {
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

  test('Media categories retain assigned assets when renamed and support mobile navigation', async () => {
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

  test('Editing a built-in media slug keeps automatic upload routing and deletion protection', async () => {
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

  test('Theme details and live layout controls fit a phone', async () => {
    const original = page.viewportSize()!;
    try {
      await page.setViewportSize({ width: 390, height: 844 });
      await page.goto('/admin/themes');
      const active = page.locator('.theme-gallery article[data-active=true]');
      await expect(active.locator('iframe')).toHaveAttribute('srcdoc', /<html/i);
      await active.getByRole('button', { name: '详情' }).click();
      await expect(page.locator('.theme-settings')).toBeVisible();
      await expect(page.locator('.theme-workspace iframe')).toHaveAttribute('srcdoc', /<html/i);
      await page.goto('/admin/themes/home-layout');
      await expect(page.getByLabel('添加区块')).toBeVisible();
      await expect(page.locator('.section-preview iframe')).toBeVisible();
      expect(await page.locator('.studio-main').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    } finally { await page.setViewportSize(original); }
  });

  test('Plugin installation help and runtime refresh fit a phone', async () => {
    const original = page.viewportSize()!;
    try {
      await page.setViewportSize({width: 360, height: 800});
      await page.goto('/admin/plugins');
      await page.getByRole('button', {name:'安装指南'}).click();
      await expect(page.getByRole('dialog')).toContainText('plugin.wasm');
      await page.keyboard.press('Escape');
      const refresh = page.waitForResponse(r => r.url().endsWith('/admin/plugins') && r.ok());
      await page.getByRole('button', {name:'刷新列表'}).click();
      await refresh;
      await expect(page.locator('.integration-list')).toContainText('已安装');
      expect(await page.locator('.studio-main').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    } finally { await page.setViewportSize(original); }
  });

  test('API keys can be issued, renamed and revoked on a phone without exposing full keys in the list', async () => {
    const original = page.viewportSize()!;
    try {
      await page.setViewportSize({width: 360, height: 800});
      await page.goto('/admin/api-keys');
      await page.getByRole('button', {name:'新建密钥'}).click();
      await page.locator('#create-key input[required]').fill('Reader & Blog');
      const expiry = '2099-01-01T12:00';
      await page.locator('input[type=datetime-local]').fill(expiry);
      const created = page.waitForResponse(r => r.url().endsWith('/admin/api-keys') && r.request().method() === 'POST');
      await page.locator('button[form=create-key]').click();
      const { data } = await (await created).json();
      expect(data.expires_at).toBe(await page.evaluate(time => new Date(time).toISOString(), expiry));
      const dialog = page.getByRole('dialog');
      await expect(dialog.locator('textarea')).toBeVisible();
      expect((await dialog.locator('textarea').inputValue()).length).toBeGreaterThan(12);
      await page.keyboard.press('Escape');
      const row = page.locator('article').filter({hasText:'Reader & Blog'});
      await expect(row).toContainText('read_only');
      expect((await row.innerText()).includes(data.api_key)).toBe(false);
      expect(await page.locator('.studio-main').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
      await row.getByRole('button',{name:'编辑'}).click();
      await page.locator('#edit-key input').fill('Renamed reader');
      await page.locator('button[form=edit-key]').click();
      const renamed = page.locator('article').filter({hasText:'Renamed reader'});
      await renamed.getByRole('button',{name:'撤销'}).click();
      await dialog.getByRole('button',{name:'撤销'}).click();
      await expect(renamed).toHaveCount(0);
    } finally { await page.setViewportSize(original); }
  });

  test('Trash selection follows type filters and restore and purge require confirmation', async () => {
    const original = page.viewportSize()!;
    try {
      const name = 'Mobile trash fixture';
      const post = await page.request.post('/api/v1/admin/posts', {data:{title:name,status:'draft',content_md:'Test'}});
      const {data} = await post.json();
      const path = '/api/v1/admin/posts/' + data.id;
      expect((await page.request.delete(path)).ok()).toBe(true);
      await page.setViewportSize({width:360, height:800});
      await page.goto('/admin/trash');
      const row = page.locator('article').filter({hasText:name});
      await row.getByRole('checkbox').check();
      await page.locator('.trash-tabs button').filter({hasText:'标签'}).click();
      await page.locator('.trash-tabs button').filter({hasText:'文章'}).click();
      await expect(row.getByRole('checkbox')).not.toBeChecked();
      await row.getByRole('button',{name:'恢复',exact:true}).click();
      const dialog = page.getByRole('dialog');
      await dialog.getByRole('button',{name:'确认恢复'}).click();
      await expect(row).toHaveCount(0);
      expect((await page.request.delete(path)).ok()).toBe(true);
      await page.reload();
      await row.getByRole('button',{name:'永久删除'}).click();
      await page.keyboard.press('Escape');
      await expect(row).toBeVisible();
      await row.getByRole('button',{name:'永久删除'}).click();
      await dialog.getByRole('button',{name:'永久删除'}).click();
      await expect(row).toHaveCount(0);
      expect(await page.locator('.studio-main').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    } finally {await page.setViewportSize(original);}
  });

  test('Mobile backup history downloads a real archive and cancels merge restore', async () => {
    const original = page.viewportSize()!;
    try {
      await page.setViewportSize({width:360,height:800});
      await page.goto('/admin/backups');
      const row = page.locator('article').filter({hasText:'已完成'}).first();
      await row.getByRole('button',{name:'合并恢复'}).click();
      await expect(page.getByRole('dialog')).toBeVisible();
      await page.keyboard.press('Escape');
      const download = page.waitForEvent('download');
      await row.getByRole('button',{name:'下载'}).click();
      const archive = await download;
      expect(archive.suggestedFilename()).toMatch(/\.zip$/);
      expect(await archive.failure()).toBeNull();
      expect(await page.locator('.studio-main').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    } finally {await page.setViewportSize(original);}
  });

  test('Trash retention persists across settings groups and reload', async () => {
    const original = page.viewportSize()!;
    try {
      await page.setViewportSize({width:360,height:800});
      await page.goto('/admin/settings');
      const cleanup = page.locator('.pref-nav button').filter({hasText:'回收站'});
      await cleanup.click();
      const input = page.locator('.pref-field').first().locator('input').first();
      await input.fill('47');
      await input.blur();
      await page.locator('.pref-nav button').first().click();
      const saved = page.waitForResponse(r=>r.url().endsWith('/admin/settings/batch'));
      await page.getByRole('button',{name:'保存更改'}).click();
      expect((await saved).ok()).toBe(true);
      await page.reload();
      await cleanup.click();
      await expect(input).toHaveValue('47');
      expect(await page.locator('.studio-main').evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true);
    } finally {await page.setViewportSize(original);}
  });

  test('Floating actions apply without a reload and keep their saved order', async () => {
    const original = page.viewportSize()!;
    try {
      await page.setViewportSize({width:360,height:800});
      await page.goto('/admin/fab-settings');
      const enabled = page.getByRole('switch',{name:'启用 FAB'});
      const save = page.getByRole('button',{name:'保存',exact:true});
      const fab = page.locator('[data-studio-fab] [role=button]');
      await enabled.click();
      await save.click();
      await expect(fab).toHaveCount(0);
      await enabled.click();
      await page.getByRole('button',{name:'添加新操作'}).click();
      const dialog = page.getByRole('dialog');
      await dialog.getByLabel('操作名称').fill('Posts shortcut');
      await dialog.getByLabel('执行值').fill('/admin/posts');
      await dialog.getByRole('button',{name:'应用'}).click();
      await page.locator('article').last().getByRole('button',{name:'上移'}).click();
      await save.click();
      await fab.click();
      await expect(page.locator('.fab-no-scene-menu')).toContainText('Posts shortcut');
      await page.keyboard.press('Escape');
      await page.reload();
      await expect(page.locator('article').first()).toContainText('Posts shortcut');
      expect(await page.locator('.studio-main').evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true);
    } finally {await page.setViewportSize(original);}
  });

  test('Dark mobile navigation and short dialogs keep controls accessible', async () => {
    const original = page.viewportSize()!;
    try {
      await page.setViewportSize({width: 360, height: 720});
      await page.goto('/admin/api-keys');
      const menu = page.getByRole('button',{name:'打开导航'});
      await menu.click();
      const drawer = page.getByRole('dialog',{name:'后台导航'});
      await drawer.getByRole('button',{name:'深色'}).click();
      await expect(page.locator('html')).toHaveAttribute('data-theme','dark');
      await page.keyboard.press('Escape');
      await expect(menu).toBeFocused();
      await page.setViewportSize({width: 568,height:320});
      const create = page.getByRole('button',{name:'新建密钥'});
      await create.click();
      const modal = page.getByRole('dialog');
      await modal.getByRole('button',{name:'取消'}).click();
      await expect(create).toBeFocused();
      await menu.click();
      await drawer.getByRole('button',{name:'浅色'}).click();
      await page.keyboard.press('Escape');
      await expect(page.locator('html')).toHaveAttribute('data-theme','light');
    } finally {await page.setViewportSize(original);}
  });

  test('Default storefront supports keyboard search, navigation and theme switching', async () => {
    const original = page.viewportSize()!;
    try {
      const fixture = await page.request.post('/api/v1/admin/posts',{data:{title:'Colophon search fixture',content_md:'Colophon',status:'published'}});
      expect(fixture.ok()).toBe(true);
      await page.goto('/');
      await page.keyboard.press('Control+k');
      const finder = page.locator('#finder');
      await expect(finder).toBeVisible();
      await finder.locator('input').fill('Colophon');
      await expect(finder.locator('#matches a').first()).toBeVisible();
      await page.keyboard.press('Escape');
      await expect(finder).toBeHidden();
      await page.setViewportSize({width:360,height:800});
      await page.locator('#tone').click();
      await expect(page.locator('html')).toHaveAttribute('data-theme','dark');
      await page.locator('#tone').click();
      await page.locator('#store-menu summary').click();
      await expect(page.locator('#store-menu a[href="/categories"]')).toBeVisible();
      await page.keyboard.press('Escape');
      expect(await page.locator('html').evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true);
    } finally {await page.setViewportSize(original);}
  });

  test('Default reader links headings and remembers text size after resizing and reloading', async () => {
    const original = page.viewportSize()!;
    const res = await page.request.post('/api/v1/admin/posts', {data:{title:'Reader fixture',slug:'reader-fixture',status:'published',content_md:'## One\n\nExample\n\n## Two\n\nMore text'}});
    expect(res.ok()).toBe(true);
    try {
      await page.goto('/posts/reader-fixture');
      const toc = page.locator('.outline');
      await expect(toc.locator('nav a')).toHaveCount(2);
      const prose = page.locator('.article-content');
      await page.locator('#larger').click();
      await expect(prose).toHaveCSS('font-size','17.5px');
      await page.setViewportSize({width:360,height:800});
      await page.reload();
      await expect(prose).toHaveCSS('font-size','17.5px');
      await toc.locator('summary').click();
      await toc.locator('nav a').last().click();
      await expect(page).toHaveURL(/#.+$/);
      await expect(toc.locator('nav')).toBeHidden();
      await page.locator('#smaller').click();
      expect(await page.locator('html').evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true);
    } finally {await page.setViewportSize(original);}
  });

  test('Archive filter narrows live tags and links to the complete archive', async () => {
    const created = await page.request.post('/api/v1/admin/tags', {
      data: {name:'Phase6 tag', slug:'phase6-tag'},
    });
    expect(created.ok()).toBe(true);
    const tag = (await created.json()).data;
    const article = await page.request.post('/api/v1/admin/posts', {
      data: {title:'Tagged article', content_md:'Colophon', status:'published', tag_ids:[tag.id]},
    });
    expect(article.ok()).toBe(true);
    await page.goto('/tags');
    const filter = page.locator('.archive-filter');
    const item = page.locator('.tag-item a').filter({hasText:'Phase6 tag'});
    await expect(item).toBeVisible();
    await filter.fill('no-results-65992');
    await expect(item).toBeHidden();
    await filter.clear();
    await item.click();
    await expect(page).toHaveURL(/phase6-tag$/);
    await expect(page.locator('.archive-page')).toBeVisible();
    await page.goto('/search?keyword=Colophon&page_size=1');
    await page.locator('.pagination-next').click();
    await expect(page).toHaveURL(/page=2&keyword=Colophon&page_size=1/);
    const phrase = 'Colophon & "设计"';
    const response = await page.goto('/search?keyword='+encodeURIComponent(phrase));
    expect(response?.status()).toBe(200);
    await expect(page.locator('.search-form input')).toHaveValue(phrase);
    await expect(page.locator('.browse-links a[aria-current]')).toHaveAttribute('href','/search');
  });

  test('Reader account panels preserve unsaved fields and password visibility is optional', async () => {
    await page.goto('/profile');
    await expect(page.locator('#postsCount')).toHaveText(/^[1-9]\d*$/);
    const tabs = page.locator('.member-tabs button');
    await page.locator('#bio').fill('Not saved');
    await tabs.nth(1).click();
    await expect(page.locator('#currentPassword')).toBeVisible();
    await tabs.nth(2).click();
    await expect(page.locator('#commentsList').locator('..')).toBeVisible();
    await tabs.first().click();
    await expect(page.locator('#bio')).toHaveValue('Not saved');
    const guest = await page.context().browser()!.newPage({viewport:{width:360,height:740}});
    try {
      await guest.goto(new URL('/profile',page.url()).href);
      await expect(guest).toHaveURL(/member\/login\?redirect=\/profile$/);
      await guest.locator('.reveal input').check();
      await expect(guest.locator('#password')).toHaveAttribute('type','text');
      await guest.locator('.reveal input').uncheck();
      await expect(guest.locator('#password')).toHaveAttribute('type','password');
      expect(await guest.locator('html').evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true);
    } finally {await guest.close();}
  });
});
