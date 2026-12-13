import { test, expect } from '../fixtures';

export function publicContent() {
  test('5. Verify blog storefront SSR, FTS5 search, SEO endpoints, and comment moderation', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('body')).toContainText('E2E Test Site');
    await expect(page.locator('a:has-text("My First E2E Post")').first()).toBeVisible();

    await page.locator('a:has-text("My First E2E Post")').first().click();
    await expect(page).toHaveURL(/\/posts\/.+/);
    const match = page.url().match(/\/posts\/([^/?#]+)/);
    expect(match).not.toBeNull();
    const postSlug = decodeURIComponent(match![1]);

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

  test('6. Verify backup creation, secondary admin pages, and Swagger/OpenAPI endpoints', async ({ page }) => {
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
}
