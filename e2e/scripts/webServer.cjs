const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const rootDir = path.resolve(__dirname, '..', '..');
const uiDir = path.join(rootDir, 'src', 'admin', 'ui');
const tmpDir = path.join(rootDir, 'target_tmp_e2e');
const uploadDir = path.join(tmpDir, 'uploads');

function resolveRustEnv(baseEnv) {
  const env = { ...baseEnv };
  if (process.platform === 'win32') {
    const scoopRoot = env.SCOOP_PERSIST_DIR ?? path.join(require('node:os').homedir(), 'scoop', 'persist');
    const scoopRustup = path.join(scoopRoot, 'rustup', '.rustup');
    const scoopCargo = path.join(scoopRoot, 'rustup', '.cargo');
    if (!env.RUSTUP_HOME && fs.existsSync(scoopRustup)) {
      env.RUSTUP_HOME = scoopRustup;
    }
    if (!env.CARGO_HOME && fs.existsSync(scoopCargo)) {
      env.CARGO_HOME = scoopCargo;
    }
    if (env.CARGO_HOME) {
      const cargoBin = path.join(env.CARGO_HOME, 'bin');
      const pathKey = Object.keys(env).find(key => key.toUpperCase() === 'PATH') ?? 'PATH';
      env[pathKey] = [cargoBin, env[pathKey]].filter(Boolean).join(path.delimiter);
    }
  }
  env.SQLX_OFFLINE = env.SQLX_OFFLINE || 'true';
  env.NO_PROXY = '127.0.0.1,localhost';
  env.HTTP_PROXY = '';
  env.HTTPS_PROXY = '';
  return env;
}

function run(cmd, args, options = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(cmd, args, {
      shell: true,
      stdio: 'inherit',
      ...options,
    });

    child.on('exit', (code) => {
      if (code === 0) {
        resolve();
      } else {
        reject(new Error(`${cmd} ${args.join(' ')} exited with code ${code}`));
      }
    });

    child.on('error', reject);
  });
}

function killProcessTree(child) {
  if (!child || child.killed || !child.pid) return;
  try {
    if (process.platform === 'win32') {
      execFileSync('taskkill', ['/pid', String(child.pid), '/T', '/F'], {
        stdio: 'ignore',
      });
    } else {
      child.kill('SIGTERM');
    }
  } catch {
    // Process may have already exited.
  }
}

async function main() {
  const env = resolveRustEnv(process.env);
  const distIndex = path.join(rootDir, 'src', 'admin', 'dist', 'index.html');
  const skipUiBuild = process.env.E2E_SKIP_UI_BUILD === '1' && fs.existsSync(distIndex);

  if (!skipUiBuild) {
    await run('npm', ['run', 'build'], { cwd: uiDir, env });
  }

  // The E2E receiver listens on loopback. Release builds do not use test-mode.
  await run('cargo', ['build', '-p', 'colophon-server', '--bin', 'colophon', '--features', 'test-mode'], {
    cwd: rootDir,
    env,
  });

  fs.rmSync(tmpDir, { recursive: true, force: true });
  fs.mkdirSync(uploadDir, { recursive: true });

  const dbPath = path.join(tmpDir, 'colophon.db').replace(/\\/g, '/');
  const serverEnv = {
    ...env,
    COLOPHON__SERVER__HOST: '127.0.0.1',
    COLOPHON__SERVER__PORT: '2002',
    COLOPHON__DATABASE__URL: `sqlite://${dbPath}?mode=rwc`,
    COLOPHON__STORAGE__UPLOAD_DIR: uploadDir,
    COLOPHON__STORAGE__STATIC_DIR: path.join(rootDir, 'static'),
    COLOPHON__THEME__THEME_DIR: path.join(rootDir, 'themes'),
    COLOPHON__PATHS__ADMIN_DIST_DIR: path.join(rootDir, 'src', 'admin', 'dist'),
    COLOPHON__RUNTIME__MODE: 'development',
  };

  const binName = process.platform === 'win32' ? 'colophon.exe' : 'colophon';
  const targetDir = path.resolve(rootDir, env.CARGO_TARGET_DIR || 'target');
  const binPath = path.join(targetDir, 'debug', binName);

  const server = spawn(binPath, [], {
    cwd: tmpDir,
    env: serverEnv,
    stdio: 'inherit',
  });

  let cleaned = false;
  const cleanup = () => {
    if (cleaned) return;
    cleaned = true;
    killProcessTree(server);
  };

  process.on('SIGINT', () => {
    cleanup();
    process.exit(0);
  });
  process.on('SIGTERM', () => {
    cleanup();
    process.exit(0);
  });
  process.on('exit', cleanup);

  server.on('exit', (code) => {
    process.exit(code ?? 0);
  });

  server.on('error', (err) => {
    console.error('[e2e-webserver] failed to start colophon server:', err);
    process.exit(1);
  });
}

main().catch((err) => {
  console.error('[e2e-webserver] bootstrap failed:', err);
  process.exit(1);
});
