import { test as base, expect, type Page, type Response } from '@playwright/test';

// A single installation and browser session are shared across the serial flow.
// The page fixture scopes error listeners to one test, including failed tests.
export const test = base.extend<{}, { site: Page }>({
  site: [async ({ browser }, use, workerInfo) => {
    const context = await browser.newContext({
      baseURL: workerInfo.project.use.baseURL,
      locale: 'zh-CN',
    });
    try {
      await use(await context.newPage());
    } finally {
      await context.close();
    }
  }, { scope: 'worker' }],
  page: async ({ site }, use) => {
    const pageErrors: string[] = [];
    const serverErrors: string[] = [];
    const onError = (error: Error) => pageErrors.push(error.message);
    const onResponse = (response: Response) => {
      if (response.status() >= 500) serverErrors.push(`${response.status()} ${response.url()}`);
    };
    site.on('pageerror', onError);
    site.on('response', onResponse);
    try {
      await use(site);
    } finally {
      site.off('pageerror', onError);
      site.off('response', onResponse);
    }
    expect(pageErrors, 'Uncaught page errors detected').toEqual([]);
    expect(serverErrors, 'HTTP 5xx responses detected').toEqual([]);
  },
});

export { expect };

export const TINY_PNG_BUFFER = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==',
  'base64',
);
