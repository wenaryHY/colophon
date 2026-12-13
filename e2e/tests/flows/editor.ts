import { test, expect, TINY_PNG_BUFFER } from '../fixtures';

export function editor() {
  test('3. Create post, test CodeMirror <-> Tiptap Markdown round-trip, publish and record revisions', async ({ page }) => {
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

  test('4. Upload media through Admin UI and verify /uploads static serving', async ({ page }) => {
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

  test('Document properties preserve the editor and a mobile draft can be recovered', async ({ page }) => {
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
}
