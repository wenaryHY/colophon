import { test, expect } from '../fixtures';

export function integrations() {
  test('Public field selection and conditional caching',async({page})=>{
    const url='/api/v1/posts?fields=id,title';
    const first=await page.request.get(url);
    expect(first.status()).toBe(200);
    const etag=first.headers().etag;
    expect(etag).toBeTruthy();
    for(const item of (await first.json()).data.items) expect(Object.keys(item).sort()).toEqual(['id','title']);
    expect((await page.request.get(url,{headers:{'If-None-Match':etag}})).status()).toBe(304);
    expect((await page.request.get(url+',content_md')).status()).toBe(400);
  });

  test('Scoped keys enforce draft boundaries, conditional writes and revocation', async ({ page }) => {
    const api = page.request;
    const keys = '/api/v1/admin/api-keys';
    const posts = '/api/v1/admin/posts';
    const issue = await api.post(keys, { data: { name:'Writer', permissions:'posts:drafts,posts:write,posts:preview' } });
    expect(issue.status()).toBe(200);
    const { data:key } = await issue.json();
    const headers = { 'X-API-Key': key.api_key };
    expect((await api.get(keys,{headers})).status()).toBe(403);
    expect((await api.get('/api/v1/admin/capabilities',{headers})).status()).toBe(200);
    for (const attrs of [{status:'published'}, {scheduled_at:'2099-01-01T00:00:00Z'}]) {
      expect((await api.post(posts,{headers,data:{title:'Denied',...attrs}})).status()).toBe(403);
    }
    const create = () => api.post(posts,{headers:{...headers,'Idempotency-Key':'scoped-test'},data:{title:'Key draft'}});
    const first = await create();
    expect(first.status()).toBe(200);
    const {data:post} = await first.json();
    expect((await (await create()).json()).data.id).toBe(post.id);
    const path = posts+'/'+post.id;
    const sessionPreview = await api.post(path+'/preview-token');
    expect(sessionPreview.status()).toBe(200);
    const [url, token] = (await sessionPreview.json()).url.split('#');
    const readSession = (path = url) => api.get(path, {headers: {Authorization: 'Bearer ' + token}});
    expect((await readSession()).status()).toBe(200);
    expect((await readSession(url+'-other')).status()).toBe(401);
    const issuePreview = await api.post(path+'/preview-token',{headers});
    expect(issuePreview.status()).toBe(200);
    const [preview, secret] = (await issuePreview.json()).url.split('#');
    const readPreview = (url:string) => api.get(url,{headers:{Authorization:'Bearer '+secret}});
    const draft = await readPreview(preview);
    expect(draft.status()).toBe(200);
    expect(draft.headers()['cache-control']).toBe('no-store');
    expect(draft.headers()['x-robots-tag']).toBe('noindex');
    const invalid = await readPreview(preview+'-other');
    expect(invalid.status()).toBe(401);
    expect(invalid.headers()['referrer-policy']).toBe('no-referrer');
    const update = (data:object) => api.patch(path,{headers:{...headers,'If-Match':String(post.revision)},data});
    expect((await update({status:'published'})).status()).toBe(403);
    expect((await update({title:'Updated'})).status()).toBe(200);
    expect((await readPreview(preview)).status()).toBe(403);
    expect((await readSession()).status()).toBe(403);
    expect((await update({title:'Stale'})).status()).toBe(409);
    expect((await api.delete(path,{headers})).status()).toBe(403);
    expect((await api.delete(keys+'/'+key.id)).ok()).toBe(true);
    expect((await api.get(path,{headers})).status()).toBe(401);
    expect((await api.delete(path)).ok()).toBe(true);
  });

  test('Theme details and live layout controls fit a phone', async ({ page }) => {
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

  test('Plugin installation help and runtime refresh fit a phone', async ({ page }) => {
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

  test('API keys can be issued, renamed and revoked on a phone without exposing full keys in the list', async ({ page }) => {
    const original = page.viewportSize()!;
    try {
      await page.setViewportSize({width: 360, height: 800});
      await page.goto('/admin/api-keys');
      await page.getByRole('button', {name:'新建密钥'}).click();
      await page.locator('#create-key input[required]').fill('Reader & Blog');
      const permissions = page.locator('#create-key select');
      await permissions.selectOption('scoped');
      const scopes = page.locator('.key-scopes');
      await expect(scopes.getByRole('checkbox')).toHaveCount(10);
      await expect(scopes.locator('small')).toHaveCount(10);
      await scopes.getByRole('checkbox', {name:/读取文章与草稿/}).check();
      await expect(scopes).toContainText('backup:restore');
      expect(await scopes.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
      await permissions.selectOption('read_only');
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
}
