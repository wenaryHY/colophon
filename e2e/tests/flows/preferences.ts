import { test, expect } from '../fixtures';

export function preferences() {
  test('Floating actions apply without a reload and keep their saved order', async ({ page }) => {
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

  test('Dark mobile navigation and short dialogs keep controls accessible', async ({ page }) => {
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
}
