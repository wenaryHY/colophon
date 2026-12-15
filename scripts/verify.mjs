import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');

function buildEnv() {
  const env = { ...process.env };
  if (process.platform === 'win32') {
    const scoopRoot = env.SCOOP_PERSIST_DIR ?? path.join(os.homedir(), 'scoop', 'persist');
    const scoopRustup = path.join(scoopRoot, 'rustup', '.rustup');
    const scoopCargo = path.join(scoopRoot, 'rustup', '.cargo');
    if (!env.RUSTUP_HOME && fs.existsSync(scoopRustup)) {
      env.RUSTUP_HOME = scoopRustup;
    }
    if (!env.CARGO_HOME && fs.existsSync(scoopCargo)) {
      env.CARGO_HOME = scoopCargo;
    }
    if (env.CARGO_HOME) {
      const pathKey = Object.keys(env).find(key => key.toUpperCase() === 'PATH') ?? 'PATH';
      env[pathKey] = [path.join(env.CARGO_HOME, 'bin'), env[pathKey]].filter(Boolean).join(path.delimiter);
    }
  }
  env.SQLX_OFFLINE = 'true';
  env.NO_PROXY = '127.0.0.1,localhost';
  env.HTTP_PROXY = '';
  env.HTTPS_PROXY = '';
  return env;
}

const steps = [
  ['cargo', ['fmt', '--all', '--check']],
  ['cargo', ['clippy', '--workspace', '--', '-D', 'warnings']],
  ['cargo', ['check', '-p', 'colophon-core', '--no-default-features']],
  ['cargo', ['check', '-p', 'colophon-schema-cli']],
  ['cargo', ['test', '--workspace', '--quiet']],
  ['cargo', ['test', '-p', 'colophon-server', '--features', 'test-mode', '--quiet']],
  ['npm', ['run', 'lint', '--prefix', 'src/admin/ui']],
  ['npm', ['test', '--prefix', 'src/admin/ui']],
  ['npm', ['run', 'build', '--prefix', 'src/admin/ui']],
  ['npm', ['run', 'test:e2e'], { E2E_SKIP_UI_BUILD: '1' }],
];

const baseEnv = buildEnv();

for (const [index, [cmd, args, extraEnv]] of steps.entries()) {
  const label = `${cmd} ${args.join(' ')}`;
  console.log(`\n==> [${index + 1}/${steps.length}] ${label}`);
  const result = spawnSync(cmd, args, {
    cwd: rootDir,
    shell: true,
    stdio: 'inherit',
    env: extraEnv ? { ...baseEnv, ...extraEnv } : baseEnv,
  });
  if (result.status !== 0) {
    console.error(`\nStep failed (${result.status ?? 'signal'}): ${label}`);
    if (process.platform === 'win32') {
      console.error('Hint: If Windows reported "os error 5" on target\\debug\\colophon.exe, stop `npm run dev:watch` first and re-run `npm run verify`.');
    }
    process.exit(result.status || 1);
  }
}

console.log('\nAll verification checks passed!');
