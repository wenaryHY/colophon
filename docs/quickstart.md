# Quick Start

Colophon compiles to a single static binary — no reverse proxy, no separate Node process, and no external database required. You will be writing in under two minutes.

## Prerequisites

- **Rust 1.94+** — `rustup default stable`
- **Node.js 22.12+** — for building the React admin panel
- **mold** — required by the repository’s Cargo config for x86_64 GNU/Linux builds (`sudo apt install mold` on Debian and Ubuntu)

Verify your toolchain:

```bash
rustc --version   # rustc 1.94.0 or later
node --version    # v22.12.0 or later
mold --version   # x86_64 GNU/Linux only
```

## Install & Run

```bash
git clone https://github.com/wenaryHY/colophon.git
cd colophon
npm ci --prefix src/admin/ui
npm run build --prefix src/admin/ui
SQLX_OFFLINE=true cargo build --locked --release -p colophon-server --bin colophon
./target/release/colophon
```

Open **http://localhost:2000/admin** — the setup wizard guides you through creating your admin account and picking a theme. No config file editing required.

On first launch, Colophon creates a SQLite database at `colophon.db` in the working directory, runs migrations automatically, and starts serving on port 2000. Both the admin panel and the public site share the same port.

## First Post

1. Click **"New Post"** in the sidebar.
2. Write in Markdown (source mode) or switch to WYSIWYG with the toggle in the toolbar.
3. Add tags, a category, and an excerpt in the right sidebar.
4. Click **"Publish"**.

Your post is now live at `http://localhost:2000/posts/{slug}` — for example, if your slug is `hello-world`, visit `http://localhost:2000/posts/hello-world`.

## Deploy to a VPS

For initial installation, see the [systemd service unit](../deploy/colophon.service) and [single-binary example](../examples/single-binary-blog/README.md). For an existing systemd installation, copy `.env.deploy.example` to `.env.deploy` and check the remote executable, database, service and health URL before running `bash deploy-fast.sh`. The Windows wrapper and `scripts/deploy.sh` use the same upgrade procedure.

Use a Linux or WSL build host matching the server architecture. Install rustup, musl-tools, binutils, Node.js and OpenSSH. The remote user needs Python 3.9+ with SQLite, write access to the installation and backup directories, and permission to control the service.

The script builds a static musl executable, stops the service, makes an integrity-checked SQLite snapshot, then switches the executable and any existing admin bundle. A failed start or unhealthy database triggers a file rollback and restart. It leaves database restoration to the operator to avoid discarding writes. Keep backups of external media and custom files. Disk theme overrides and systemd settings remain untouched. Allow downtime for the SQLite copy and check, especially with large media libraries.

If you prefer Docker:

```bash
docker build -t colophon .
docker run -d \
  -p 2000:2000 \
  -e COLOPHON__AUTH__SECRET="$(openssl rand -hex 32)" \
  -v colophon-uploads:/app/uploads \
  -v colophon-backups:/app/backups \
  -v colophon-data:/app/data \
  colophon
```

The image supports Linux amd64 and arm64 and includes Litestream for optional replication. Keep the same auth secret and data volume when replacing containers. The image uses the embedded UI and default theme. Mount additional volumes for custom themes, plugins and static assets at `/app/themes`, `/app/plugins` and `/app/static`. Keep those directories writable by the container user.

To verify first setup and persistence with a disposable data volume and a random loopback port, run `python3 scripts/test_docker.py colophon`.

## Next Steps

- [Plugin Development](./plugin-guide.md) — extend Colophon with Extism WebAssembly plugins
- [Webhook Configuration](./webhook-guide.md) — trigger external services on post events
- [Architecture Overview](./architecture.md) — understand the design and performance characteristics
