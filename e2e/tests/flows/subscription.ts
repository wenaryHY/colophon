import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';

export async function checkSubscription(page: Page, slug: string, title: string, excerpt: string) {
  const redirect = await page.request.get('/feed', {maxRedirects: 0});
  expect(redirect.status()).toBe(308);
  expect(redirect.headers().location).toBe('/rss.xml');
  const feed = await page.request.get('/rss.xml');
  const sitemap = await page.request.get('/sitemap.xml');
  expect(feed.status()).toBe(200);
  expect(sitemap.status()).toBe(200);
  expect(feed.headers()['content-type']).toContain('application/atom+xml');
  expect(sitemap.headers()['content-type']).toContain('application/xml');

  const result = await page.evaluate(([atom, xml, title]) => {
    const parse = (text: string) => {
      const doc = new DOMParser().parseFromString(text, 'application/xml');
      if (doc.querySelector('parsererror')) throw Error('Invalid XML: ' + doc.querySelector('parsererror')?.textContent);
      return doc;
    };
    const feed = parse(atom);
    const map = parse(xml);
    const entries = [...feed.querySelectorAll('entry')];
    const entry = entries.find(node => node.querySelector('title')?.textContent === title);
    const href = entry?.querySelector('link')?.getAttribute('href');
    return {
      namespace: feed.documentElement.namespaceURI,
      site: feed.querySelector('feed > title')?.textContent,
      self: feed.querySelector('link[rel=self]')?.getAttribute('href'),
      dates: [...feed.querySelectorAll('published,updated')].map(e => e.textContent),
      description: entry?.querySelector('content')?.textContent,
      href, id: entry?.querySelector('id')?.textContent,
      indexed: [...map.querySelectorAll('loc')].some(e => e.textContent === href),
      alternate: [...map.getElementsByTagNameNS('http://www.w3.org/1999/xhtml','link')].some(e => e.getAttribute('href') === href),
    };
  }, [await feed.text(),await sitemap.text(),title]);
  expect(result.namespace).toBe('http://www.w3.org/2005/Atom');
  expect(result.site).toBe('订阅 & Colophon');
  expect(result.self).toBe(new URL('/rss.xml', page.url()).href);
  expect(result.href).toBe(new URL('/posts/' + slug, page.url()).href);
  expect(result.id).toBe(result.href);
  expect(result.description).toBe(excerpt);
  expect(result.dates.length).toBeGreaterThanOrEqual(3);
  for (const value of result.dates) {
    expect(value).toMatch(/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
    expect(Number.isFinite(Date.parse(value!))).toBe(true);
  }
  expect(result.indexed).toBe(true);
  expect(result.alternate).toBe(true);
  await page.goto(result.href!);
  await expect(page.locator('link[rel=alternate][type="application/atom+xml"]')).toHaveAttribute('href','/rss.xml');
  await expect.poll(() => page.locator('img[alt="订阅配图"]').first().evaluate(img => (img as HTMLImageElement).naturalWidth)).toBeGreaterThan(0);
}

export function subscriptionVisibility() {
  test('Subscriptions and sitemap exclude private, draft and trashed posts', async ({page}) => {
    const api = '/api/v1/admin/posts';
    const ids = new Set<string>();
    try {
      for (const [kind,status,visibility] of [
        ['private','published','private'], ['draft','draft','public'], ['deleted','published','public'],
      ]) {
        const slug = 'subscription-hidden-' + kind;
        const response = await page.request.post(api,{data:{slug,title:slug,content_md:'Hidden',status,visibility}});
        expect(response.ok()).toBe(true);
        const {data: post} = await response.json();
        expect(post.slug).toBe(slug);
        ids.add(post.id);
        if (kind === 'deleted') {
          expect((await page.request.delete(api+'/'+post.id)).ok()).toBe(true);
          ids.delete(post.id);
        }
      }
      for (const endpoint of ['/rss.xml','/sitemap.xml']) {
        const response = await page.request.get(endpoint);
        expect(response.status()).toBe(200);
        expect(await response.text()).not.toContain('subscription-hidden-');
      }
    } finally {
      for (const id of ids) await page.request.delete(api+'/'+id);
    }
  });
}
