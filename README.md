# Colophon

[![English](https://img.shields.io/badge/lang-English-blue)](README.md)
[![中文](https://img.shields.io/badge/lang-中文-ff6b35)](README.zh-CN.md)

Colophon is a self-hosted CMS for a themed blog or a headless site. One executable serves the site, admin and REST API with SQLite WAL. The server runs without Node.js, an external database or a reverse proxy.

The default Linux x86_64 build is **about 50 MB** unpacked and **about 20 MB** as a compressed download. In our minimal deployment test, idle RSS was **about 25 MB**. [Measurement details](#performance-and-roadmap)

Linux release builds for x86_64 and ARM64 use static musl and rustls. Packaging rejects an ELF interpreter, shared libraries or versioned glibc imports. Both architectures must start in Debian 12, Ubuntu 22.04 and Rocky Linux 9 containers.

## Quick start

Download your platform archive from [GitHub Releases](https://github.com/wenaryHY/colophon/releases). Put the executable in an empty directory, run it from that directory, and open `http://127.0.0.1:2000/admin` to complete setup. The default configuration, admin bundle and default theme are embedded. Colophon creates its database and working directories on first launch.

- [Single-binary blog](examples/single-binary-blog/README.md)
- [Headless CMS with Astro](examples/headless-astro/README.md)

### Build from source

The Rust workspace lives in `crates/` and `src-tauri/`. The root `src/admin/ui/` contains the admin frontend. Keep `.colophon.lock` for Schema CLI change tracking. Only the placeholder under `uploads/` is tracked. [Architecture diagrams](docs/assets/) · [Remote CLI and stdio MCP guide (Chinese)](docs/remote.md) · [CLI and MCP design (Chinese)](docs/terminal-headless-design.md)

Use Rust 1.94 or newer and Node.js 22.12 or newer. The repository's Linux x86-64 Cargo configuration uses the `mold` linker.

```sh
npm ci --prefix src/admin/ui
npm run build --prefix src/admin/ui
SQLX_OFFLINE=true cargo build --locked --release -p colophon-server --bin colophon
```

The executable is in `target/release/`. Run `npm run dev:watch` for development or `npm run verify` for the local acceptance suite.

### HTTPS and storage

Configure `[tls]` in `config/local.toml`. `off` serves HTTP. `acme` issues and renews certificates using HTTP-01 or TLS-ALPN-01. `manual` loads the PEM files at `cert_path` and `key_path`. Set a unique `COLOPHON__AUTH__SECRET` for production. [ACME example](examples/single-binary-blog/config.toml)

Media uses `SqliteBlobStorage` by default (`[storage].driver = "sqlite"`). The `local` driver uses the upload directory. The `s3` driver requires a build with `--features s3` and an S3-compatible service.

```sh
colophon migrate-media --from local --to sqlite --dry-run
```

Remove `--dry-run` to copy the media and then configure the destination driver. Use the admin backup workflow while the server runs. Stop Colophon cleanly before copying the database file itself. Local or S3 media, disk overrides and custom HTML pages require separate copies when migrating by database file.

## Architecture

```
                  ┌──────────────────────────────────┐
                  │      Axum Router (port 2000)      │
                  └──────────────┬───────────────────┘
         ┌───────────────────────┼──────────────────────┐
         │                       │                      │
    /api/v1/*               /admin/*               /* (public)
         │                       │                      │
   JWT / API Key           SPA handler            Theme renderer
    auth layer            (React, embedded)       (MiniJinja + DB)
         │                       │                      │
   Handler -- SQLite            --         Filter hooks (pre-render)
         │                                          │
   Filter hooks (pre-save)                   Render HTML
         │                                          │
   DB commit                                     Response
         │
   Action hooks (fire-and-forget)
         │
   Webhooks / Plugins / Email
```

- **Backend:** Rust + Axum 0.8 + SQLite with WAL mode (via `sqlx`)
- **Frontend:** React 19 + TypeScript + Vite 8, compiled and embedded at build time
- **Auth:** Argon2id password hashing, JWT with refresh tokens, session cookies, API keys
- **Templates:** MiniJinja engine; themes are ZIP archives with a `theme.toml` manifest and visual config panel
- **Search:** SQLite FTS5 virtual tables, incrementally rebuilt on content change
- **Desktop:** Tauri 2 (optional), running the server in-process

## Features

### Content

| Feature | Description |
|---|---|
| Dual content types | Posts and Pages with separate URL namespaces |
| Dual-mode editor | Tiptap visual editing and CodeMirror Markdown source. Articles with cards use the visual editor |
| Sections and cards | Reorder theme sections on the homepage and saved pages with iframe preview. Articles support callouts, galleries, columns, buttons and article cards |
| Hierarchical taxonomy | Nested category trees with multi-tag association |
| Full-text search | SQLite FTS5 with incremental indexing on content change |
| SEO toolkit | Auto-generated sitemap, robots.txt, OpenGraph and JSON-LD metadata |
| Unified trash bin | Posts, categories, tags, and comments share one trash with scheduled purge |

### Media

| Feature | Description |
|---|---|
| Media library | Categories and SQLite BLOB, local or S3-compatible storage |
| Default uploads | PNG, JPEG (JPG), WebP, GIF, MP4, WebM, MP3, WAV and OGG |
| Optional uploads | Enable SVG, M4A, PDF, ZIP, TXT or MD under **Site settings → Media**. SVGs are sanitized before storage. Documents and archives download as attachments. |
| Allow all file types | Off by default. Confirm the warning before enabling. SVG sanitization still applies. Scripts, HTML, XML and unknown files are served as sandboxed downloads. Verify files before opening them. |
| Cover images | Per-post cover with automatic thumbnail generation |

### Publishing

| Feature | Description |
|---|---|
| Comment system | Moderation queue with real-time WebSocket push |
| Webhook callbacks | HTTP POST on post lifecycle events with retry and timeout |
| Post lifecycle tracking | Action history for publish, update, trash events |

### Security

| Feature | Description |
|---|---|
| Password hashing | Argon2id with random per-password salt |
| Session management | HTTP-only cookies, 7-day expiry, server-side revocation |
| Brute-force protection | Login rate limiting via `governor` |
| Content sanitization | User-submitted HTML cleaned through `ammonia` |
| Spam prevention | Built-in honeypot fields + optional Cloudflare Turnstile |

### DevOps

| Feature | Description |
|---|---|
| Single binary deploy | Copy the executable and run it |
| One-command deploy script | Builds, uploads, backs up DB, restarts service, health-checks |
| Backup & restore | Local snapshot with one-click restore and cron scheduling |
| API versioning | `/api/v1/` stable routes with legacy fallback |

### Admin UX

| Feature | Description |
|---|---|
| Modern stack | React 19 + TypeScript + Vite 8, embedded at build time |
| Responsive design | Three-breakpoint sidebar, card-ified table layout on mobile |
| Live preview | FAB trigger with inline, modal, and new-tab preview modes |
| Theme config | Visual configuration panel per theme (color, layout, text options) |
| i18n | Admin interface supports multiple languages |

## Extension

Colophon offers two extension paths, designed for different levels of technical investment.

### Webhooks (zero-code)

```
 ┌──────────┐   post.after_publish    ┌──────────────┐
 │ Colophon │ ──────────────────────► │ Your Service │
 └──────────┘   HTTP POST + JSON      └──────────────┘
                                        (rebuild, notify,
                                         index, archive...)
```

Configure webhook URLs in the admin panel. Colophon fires an HTTP POST with a JSON payload on every post lifecycle event. Built-in retry logic, concurrency control, and delivery logging. See [Webhook Guide](docs/webhook-guide.md).

### Plugins (WebAssembly, dynamic sandboxing)

```
 ┌──────────┐
 │ Colophon │
 │          │   Extism SDK
 │ ┌──────┐ │   ┌─────────────┐
 │ │ Core │◄┼───┤ Plugin.wasm │   hooks()           -- lifecycle filters/actions
 │ └──────┘ │   │ (sandboxed) │   settings()        -- custom runtime configuration
 │          │   └─────────────┘
 │ Admin UI │
 └──────────┘
```

Plugins are pre-compiled WebAssembly (`.wasm`) modules discovered from the `plugins/` directory. They run dynamically inside a secure WebAssembly sandbox powered by **Extism**, requiring no recompilation of the main Rust binary.

Each plugin is strictly isolated:
- **Zero Network/FS Access** -- Network and file system calls are blocked by default.
- **Resource Limits** -- Capped memory footprint (10 MB max) and runtime execution timeout (5s max).
- **Webhooks & Hooks** -- Register Filter hooks (synchronous, mutate data) and Action hooks (fire-and-forget, non-blocking) to extend system logic dynamically.

Enable or disable plugins instantly from the admin panel. See [Plugin Guide](docs/plugin-guide.md).

## Performance and roadmap

For a minimal Linux deployment, the server passes the memory check when its idle resident set size (RSS) is **64 MB or less** (1 MB = 1,000,000 bytes). Reducing idle RSS below 20 MB remains a long-term optimization goal. Actual usage varies with the platform, configuration and enabled features. [Benchmark baseline and methodology](crates/colophon-server/benches/BASELINE.md)

The [Linux x86_64 build at fc7f574](https://github.com/wenaryHY/colophon/actions/runs/49128681726) measured **50.47 MB** for the executable and **20.36 MB** for the `.tar.gz` archive. On Debian under WSL2, the server ran in production mode without plugins. Idle RSS ranged from **23.51 to 27.20 MB** across 60 samples. We measured after first launch, publishing, restarting, and viewing the homepage and an article. Each check started after 15 seconds at rest and collected 15 samples at two-second intervals.

An [earlier plugin test at d2e3ab5](https://github.com/wenaryHY/colophon/actions/runs/49031044925) used the sample Wasm plugin and 18 logical CPUs. Cold-cache idle RSS reached 70.93 MB after publishing and fell to 33.72 MB after a restart and page views. These samples exclude peaks during active work.

Planned work includes Wasm instance reuse, localized articles and pages, and desktop packaging.

## Static export

```sh
colophon export --output ./static-data
```

Use the exported `posts.json` and media in a static site generator, or fetch articles directly at build time with the [Astro REST example](examples/headless-astro/README.md).

## Community

- **Issues**: [github.com/wenaryHY/colophon/issues](https://github.com/wenaryHY/colophon/issues)
- **Contributing**: [CONTRIBUTING.md](CONTRIBUTING.md)
- **Discussions**: [github.com/wenaryHY/colophon/discussions](https://github.com/wenaryHY/colophon/discussions)

Pull requests are welcome. See the [Contributing Guide](CONTRIBUTING.md) for setup instructions and the full workflow.

<details>
<summary>Upgrading from an older version</summary>

**v1.0.0** accepts only API keys starting with `col_`. When upgrading, create new keys in the admin panel and update the environment variables used by your CLI, MCP clients and CI.

</details>

## License

**AGPLv3** (starting from v1.0.0). See [LICENSE](LICENSE).

You may self-host Colophon for free under the terms of the AGPLv3. If you wish to offer Colophon as a commercial SaaS without releasing your modifications, contact the authors to discuss an alternative license.
