// Usage: node e2e/scripts/videoMemory.cjs <image> [--report-only] [--cooldown=60]
// Run against an isolated Linux container. Upload and playback are separate
// processes so the high-water mark measures reads rather than multipart parsing.
const { request } = require('@playwright/test');
const { execFileSync } = require('node:child_process');
const { randomBytes } = require('node:crypto');
const { setTimeout: sleep } = require('node:timers/promises');
const assert = require('node:assert/strict');

const [image, ...args] = process.argv.slice(2);
const cooldown = Number(args.find(x => x.startsWith('--cooldown='))?.split('=')[1] ?? 2);
const block = 64 * 1024;
const docker = (...args) => execFileSync('docker', args, { encoding: 'utf8', timeout: 45000 }).trim();

function memory(container) {
  const status = docker('exec', container, 'cat', '/proc/1/status');
  assert.match(status, /^Name:\s+colophon$/m, 'PID 1 must be the server process');
  const mb = key => Number((Number(status.match(new RegExp(key + ':\\s+(\\d+) kB'))[1]) * 1024 / 1e6).toFixed(2));
  return { rss: mb('VmRSS'), peak: mb('VmHWM') };
}

async function connect(container) {
  const port = docker('port', container, '2000/tcp').split(':').pop();
  const origin = 'http://127.0.0.1:' + port;
  const api = await request.newContext({baseURL: origin, extraHTTPHeaders: {Origin: origin}, timeout: 30000});
  for (let i = 0; i < 60; i++) {
    const res = await api.get('/api/v1/health', {timeout: 1500}).catch(() => null);
    if (res?.ok() && (await res.json()).db === 'ok') return {api, origin};
    await sleep(250);
  }
  await api.dispose();
  throw Error('Colophon did not start');
}

async function upload(container, mib) {
  const {api, origin} = await connect(container);
  try {
    const setup = await api.post('/api/v1/setup/initialize', {data: {
      site_title: 'Sample', site_description: 'Test', site_url: origin, admin_url: origin + '/admin',
      allow_register: false, username: 'bench', email: 'bench@example.com', password: randomBytes(16).toString('hex')
    }});
    assert.ok(setup.ok(), 'setup failed');
    if (mib > 10) {
      const settings = await api.patch('/api/v1/admin/settings/batch', {data: {settings: {max_upload_size_mb: '64'}}});
      assert.ok(settings.ok(), 'upload limit update failed');
    }
    const payload = Buffer.alloc(mib * 1024 * 1024, 7);
    const res = await api.post('/api/v1/admin/media', {
      multipart: {file: {name: 'sample.mp4', mimeType: 'video/mp4', buffer: payload}}
    });
    assert.ok(res.ok(), 'upload failed');
    return new URL((await res.json()).data.public_url, origin).pathname;
  } finally {
    await api.dispose();
  }
}

async function measure(driver, mib) {
  const id = docker('run', '-d', '-p', '127.0.0.1::2000', '--memory', '640m',
    '-e', 'COLOPHON__AUTH__SECRET=' + randomBytes(32).toString('hex'),
    '-e', 'COLOPHON__STORAGE__DRIVER=' + driver, image);
  let api;
  try {
    const path = await upload(id, mib);
    docker('restart', '-t', '5', id);
    ({api} = await connect(id));
    await sleep(1000);
    const before = memory(id);
    async function part(index) {
      const start = index * block;
      const end = start + block - 1;
      const res = await api.get(path, {headers: {Range: 'bytes=' + start + '-' + end}});
      assert.equal(res.status(), 206);
      assert.equal(res.headers()['content-range'], 'bytes ' + start + '-' + end + '/' + mib * 1024 * 1024);
      assert.ok((await res.body()).equals(Buffer.alloc(block, 7)), 'wrong payload');
    }
    await part(0);
    const single = memory(id);
    await Promise.all([1, 2, 3].map(part));
    const triple = memory(id);
    await sleep(cooldown * 1000);
    const after = memory(id);
    // Deep seeks can fault all preceding SQLite overflow pages into RSS.
    const blocks = mib * 1024 * 1024 / block;
    await Promise.all([blocks - 1, blocks - 2, blocks - 3].map(part));
    const seek = memory(id);
    console.log(JSON.stringify({driver, mib, before, single, triple, cooldown, after, seek}));
    // Leave headroom for allocator and page-cache differences. A single full
    // 32 MiB allocation already exceeds this budget, even without concurrency.
    return seek.peak - before.rss < 24 && after.rss < 64;
  } finally {
    try { await api?.dispose(); } finally { docker('rm', '-fv', id); }
  }
}

async function main() {
  assert.ok(image && !image.startsWith('-') && Number.isFinite(cooldown) && cooldown >= 0);
  const failures = [];
  for (const mib of [8, 32]) {
    for (const driver of ['local', 'sqlite']) {
      if (!await measure(driver, mib)) failures.push(driver + '-' + mib);
    }
  }
  if (!args.includes('--report-only')) assert.deepEqual(failures, [], 'video memory budget exceeded');
}

main().catch(error => { console.error(error); process.exitCode = 1; });
