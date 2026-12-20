import { test, expect } from '../fixtures';

export function installation() {
  test('1. Complete setup wizard and enter admin', async ({ page }) => {
    async function checkFallbacks() {
      for (const path of ['/nonexistent-xyz', '/a/b/c', '/feed.xml']) {
        const response = await page.request.get(path);
        expect(response.status()).toBe(404);
        expect(response.headers()['content-type']).toContain('text/html');
        expect(await response.text()).not.toMatch(/Missing request extension|CspNonce/);
      }
      for (const method of ['GET', 'POST']) {
        const response = await page.request.fetch('/api/v1/does-not-exist', {method});
        expect(response.status()).toBe(404);
        expect(response.headers()['content-type']).toContain('application/json');
        expect((await response.json()).code).toBe(40400);
      }
    }
    await checkFallbacks();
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
    await checkFallbacks();
    const firstFeed = await page.request.get('/rss.xml');
    expect(firstFeed.status()).toBe(200);
    expect(await firstFeed.text()).toMatch(/<updated>\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ<\/updated>/);
    await expect(page.locator('nav').getByRole('button', { name: '文章', exact: true })).toBeVisible({ timeout: 15_000 });
  });

  test('2. Logout and log back in cleanly', async ({ page }) => {
    await page.click('button:has-text("退出登录")');
    await expect(page.getByRole('button', { name: '登 录' })).toBeVisible({ timeout: 10_000 });

    const form = page.locator('form');
    await form.locator('input[type="text"]').fill('e2e_admin');
    await form.locator('input[type="password"]').fill('password123');
    await form.locator('button[type="submit"]').click();

    await expect(page.locator('nav').getByRole('button', { name: '文章', exact: true })).toBeVisible({ timeout: 15_000 });
  });

  test('Studio navigation works by keyboard and on a narrow screen', async ({ page }) => {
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
}
