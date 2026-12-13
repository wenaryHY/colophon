import { test, expect } from '../fixtures';

export function reader() {
  test('Default storefront supports keyboard search, navigation and theme switching', async ({ page }) => {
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

  test('Default reader links headings and remembers text size after resizing and reloading', async ({ page }) => {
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

  test('Archive filter narrows live tags and links to the complete archive', async ({ page }) => {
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

  test('Reader account panels preserve unsaved fields and password visibility is optional', async ({ page }) => {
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
}
