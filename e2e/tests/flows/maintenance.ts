import { test, expect } from '../fixtures';

export function maintenance() {
  test('Trash selection follows type filters and restore and purge require confirmation', async ({ page }) => {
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

  test('Mobile backup history downloads a real archive and cancels merge restore', async ({ page }) => {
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

  test('Trash retention persists across settings groups and reload', async ({ page }) => {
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
}
