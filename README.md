# Colophon

[![English](https://img.shields.io/badge/lang-English-blue)](README.md)
[![中文](https://img.shields.io/badge/lang-中文-ff6b35)](README.zh-CN.md)

Colophon is a self-hosted blog and headless CMS built with Rust and SQLite. One executable serves the public site, admin panel, REST API, CLI tools and an embedded stdio MCP server—without requiring Node.js, an external database or a reverse proxy.

![Colophon Markdown editor](docs/screenshots/editor.png)

[Dashboard](docs/screenshots/dashboard.png) · [Public homepage](docs/screenshots/home.png) · [Mobile reading](docs/screenshots/reader.png)

Screenshots use a local demo site with sample posts.

The default Linux x86_64 binary is about 50 MB unpacked and about 20 MB as a compressed archive, with an idle RSS of about 25 MB in a minimal deployment (see [Performance and roadmap](#performance-and-roadmap)). Linux x86_64 and ARM64 release builds are statically linked with musl and rustls, carrying no GLIBC version requirement or OpenSSL shared library dependencies, and are verified in Debian 12, Ubuntu 22.04 and Rocky Linux 9 containers.

## Quick start

Download the archive for your platform from [GitHub Releases](https://github.com/wenaryHY/colophon/releases) (each archive has a separate `.sha256` file), unpack it into an empty directory, and run the binary. For Linux x86_64, set `version` below to a tag listed on the Releases page.

```sh
version=v1.0.1
archive="colophon-$version-linux-x86_64.tar.gz"
url="https://github.com/wenaryHY/colophon/releases/download/$version/$archive"
wget "$url" "$url.sha256" &&
  sha256sum -c "$archive.sha256" &&
  tar -xzf "$archive" --strip-components=1 &&
  ./colophon
```

Open `http://127.0.0.1:2000/admin` to finish setup (on Windows, extract the `.zip` archive and run `colophon.exe`). The default configuration, admin bundle and default theme are embedded; Colophon creates its SQLite database and working directories on first launch.

See [Single-binary blog](examples/single-binary-blog/README.md) and [Headless CMS with Astro](examples/headless-astro/README.md) for deployment examples.

### Build from source

The Rust workspace lives under `crates/` and `src-tauri/`, and the admin frontend is in `src/admin/ui/`. Keep `.colophon.lock` for Schema CLI change tracking; only the placeholder under `uploads/` is tracked. Additional docs: [Remote CLI and stdio MCP guide (Chinese)](docs/remote.md) · [CLI and MCP design (Chinese)](docs/terminal-headless-design.md)

Building requires Rust 1.94+ and Node.js 22.12+ (the repository's Linux x86_64 Cargo config uses the `mold` linker):

```sh
npm ci --prefix src/admin/ui
npm run build --prefix src/admin/ui
SQLX_OFFLINE=true cargo build --locked --release -p colophon-server --bin colophon
```

The compiled executable is placed in `target/release/`. Use `npm run dev:watch` for local development or `npm run verify` for the full local verification suite.

### HTTPS and storage

Configure `[tls]` in `config/local.toml`: `off` serves plain HTTP, `acme` issues and renews certificates via HTTP-01 or TLS-ALPN-01, and `manual` loads PEM files from `cert_path` and `key_path` (see the [ACME example](examples/single-binary-blog/config.toml)). Set a unique random `COLOPHON__AUTH__SECRET` before running in production.

Media is stored in SQLite by default (`[storage].driver = "sqlite"`). Switch to `local` to store files on disk, or build with `--features s3` to use an S3-compatible service. You can preview a storage migration before copying files:

```sh
colophon migrate-media --from local --to sqlite --dry-run
```

Remove `--dry-run` to run the copy, then update the configured storage driver. Use the admin backup workflow while the server is running; if you copy the SQLite database file directly, stop Colophon cleanly first and copy any local/S3 media, disk overrides or custom HTML pages separately.

The server streams video from local files, SQLite BLOBs and optional S3 storage. A single HTTP byte range reads the requested interval. Multiple ranges and unvalidated `If-Range` requests fall back to a full stream. When an S3 public URL points directly to a bucket or CDN, that endpoint handles playback.

## Architecture

```mermaid
flowchart TD
    Router["Axum Router (port 2000)"]
    Router --> API["/api/v1/*"]
    Router --> Admin["/admin/*"]
    Router --> Public["/* (public)"]

    API --> Auth["JWT / API Key auth layer"]
    Auth --> Handler["Handler & SQLite"]
    Handler --> PreSave["Filter hooks (pre-save)"]
    PreSave --> Commit["DB commit"]
    Commit --> Action["Action hooks (non-blocking)"]
    Action --> Downstream["Webhooks / Plugins / Email"]

    Admin --> SPA["SPA handler (embedded React)"]

    Public --> Theme["Theme renderer (MiniJinja + DB)"]
    Theme --> PreRender["Filter hooks (pre-render)"]
    PreRender --> HTML["Render HTML response"]
```

- Backend: Rust, Axum 0.8 and SQLite in WAL mode via `sqlx`
- Frontend: React 19, TypeScript and Vite 8, compiled and embedded at build time
- Auth: Argon2id password hashing, JWT with refresh tokens, session cookies and scoped API keys
- Templates: MiniJinja engine; themes ship as ZIP archives with a `theme.toml` manifest and visual settings panel
- Search: SQLite FTS5 virtual tables, incrementally updated on content changes
- Desktop: Optional Tauri 2 wrapper running the server in-process

## Features

### Content

| Feature | Description |
|---|---|
| Posts and Pages | Separate content types with dedicated URL namespaces |
| Chinese titles | Generated post and page slugs stop at a syllable boundary within 48 characters before any collision suffix. Custom and existing URLs are preserved. |
| Dual-mode editor | Tiptap visual editing and CodeMirror Markdown source (articles containing card blocks use the visual editor) |
| Sections and blocks | Reorder theme sections on the homepage and saved pages with iframe preview; articles support callouts, galleries, columns, buttons and article cards |
| Hierarchical taxonomy | Nested category trees and multi-tag associations |
| Full-text search | SQLite FTS5 with incremental indexing on content changes |
| Subscriptions | Subscribe to `/rss.xml` in an Atom 1.0 reader. `/feed` redirects there. The feed lists up to 20 public summaries with links to the original pages for images and video. |
| SEO metadata | Auto-generated sitemap, robots.txt, OpenGraph and JSON-LD |
| Unified trash bin | Posts, categories, tags and comments share one trash with restore and scheduled purge |

### Media

| Feature | Description |
|---|---|
| Media library | Category management backed by SQLite BLOB, local disk or S3-compatible storage |
| Default uploads | PNG, JPEG (JPG), WebP, GIF, MP4, WebM, MP3, WAV and OGG; images convert to WebP automatically and MP4 and WebM support seeking via HTTP Range |
| Optional uploads | Enable SVG, M4A, PDF, ZIP, TXT or MD under **Site settings → Media**; SVGs are sanitized against an allowlist before storage, and documents/archives download as attachments |
| Allow all file types | Off by default and requires explicit confirmation; SVG sanitization still applies, while scripts, HTML, XML and unknown files are served as sandboxed attachments |
| Cover images | Per-post covers with automatic thumbnail generation |

### CLI and MCP

| Feature | Description |
|---|---|
| Markdown / Obsidian sync | Push local Markdown notes and referenced images directly from the terminal via `colophon post` and `colophon media` |
| Push summary | `colophon post push note.md` shows the draft revision, image counts, a temporary preview link when permitted and a publish command. Use `--json` for scripts to skip preview creation. |
| Built-in stdio MCP server | Run `colophon mcp` to connect Claude, Cursor or other MCP clients directly to your site |
| Scoped API keys | Issue `col_` API keys with 10 granular scopes (for example, allowing draft editing and media uploads without granting publish or delete access) |
| Static export | Export posts and media to static JSON via `colophon export` for use in static site generators |

### Publishing and security

| Feature | Description |
|---|---|
| Comments | Moderation queue with real-time WebSocket updates |
| Lifecycle history | Tracks publish, update and delete actions, with Webhook delivery to external services |
| Account and session security | Argon2id password hashing with per-password salts, 7-day HTTP-only cookies with server-side revocation, and login rate limiting via `governor` |
| Input and spam protection | User-submitted HTML cleaned via `ammonia`, built-in honeypot fields and optional Cloudflare Turnstile |
| Operations and backups | Single-binary deployment, one-command deploy script, local snapshot backups with cron scheduling and restore, and versioned `/api/v1/` routes |

### Admin interface

| Feature | Description |
|---|---|
| Responsive layout | Three-breakpoint sidebar and card-style tables on mobile |
| Live preview | Inline, modal and new-tab draft previews bound to post revisions with `no-store` and `noindex` headers |
| Theme configuration | Visual configuration panel generated from each theme's manifest (colors, layout, text) |
| Multilingual UI | Admin panel supports English and Chinese |

## Extensions

Beyond the REST API, Colophon supports two extension mechanisms: Webhooks and WebAssembly plugins.

### Webhooks

```mermaid
flowchart LR
    Colophon["Colophon"] -->|"post.after_publish (HTTP POST + JSON)"| Target["Your service (rebuild / notify / index / archive)"]
```

Configure target URLs in the admin panel to receive JSON HTTP POST payloads on post lifecycle events, complete with retries, concurrency control and delivery logs. See the [Webhook Guide](docs/webhook-guide.md).

### WebAssembly plugins

```mermaid
flowchart LR
    AdminUI["Admin UI"] --> Core["Colophon Core"]
    Core <-->|"Extism SDK"| Plugin["Plugin.wasm (sandboxed)"]
    Plugin --> Hooks["handle_hook(): filter or action hooks"]
    Plugin --> Settings["plugin.toml ([[settings]]): custom runtime config"]
```

Place `plugin.toml` and `plugin.wasm` together in `plugins/<id>/`. Use the manifest’s `[plugin].id` as the directory name. Restart Colophon to discover the plugin and enable it in the admin panel. Extism applies these sandbox limits by default.

- No network or host filesystem access
- 10 MiB memory cap and 5-second execution timeout
- Supports synchronous filter hooks (mutate data) and non-blocking action hooks

Plugins can be enabled or disabled from the admin panel at any time. See the [Plugin Guide](docs/plugin-guide.md).

## Performance and roadmap

For a minimal Linux deployment, the memory gate is **64 MB or less** idle RSS (1 MB = 1,000,000 bytes), while bringing idle RSS below 20 MB remains a long-term goal. Actual usage varies by platform, configuration and enabled features; see [Benchmark baseline and methodology](crates/colophon-server/benches/BASELINE.md).

In production-mode tests without plugins, the Linux x86_64 binary measured about 50.5 MB unpacked and about 20.4 MB as a `.tar.gz` archive, with idle RSS staying between 23.5 and 27.2 MB across Debian 12 and WSL2 Debian samples (covering initial startup, publishing, restart and page views). With the sample Wasm plugin enabled, cold-cache idle RSS reached 70.9 MB after publishing and dropped to 33.7 MB after a restart and page views. These figures exclude transient peaks during active requests.

Planned work for upcoming releases:

- Wasm instance reuse, localized posts and pages, and desktop packaging polish

## Static export

```sh
colophon export --output ./static-data
```

Use the exported `posts.json` and media files in any static site generator, or fetch content at build time using the [Astro REST example](examples/headless-astro/README.md).

## Community

- Issues: [github.com/wenaryHY/colophon/issues](https://github.com/wenaryHY/colophon/issues)
- Contributing: [CONTRIBUTING.md](CONTRIBUTING.md)
- Discussions: [github.com/wenaryHY/colophon/discussions](https://github.com/wenaryHY/colophon/discussions)
- Security: Please do not report vulnerabilities in public issues; see [SECURITY.md](SECURITY.md)

Pull requests are welcome. See the [Contributing Guide](CONTRIBUTING.md) for local setup and workflow details.

<details>
<summary>Upgrading from an older version</summary>

Starting with **v1.0.0**, Colophon only accepts API keys beginning with `col_`. If you are upgrading an existing database, issue new keys in the admin panel and update the environment variables used by your CLI, MCP clients and CI.

</details>

## License

**AGPLv3** (starting from v1.0.0). See [LICENSE](LICENSE).

You may self-host Colophon for free under the terms of the AGPLv3. If you want to offer Colophon as a commercial SaaS without releasing your modifications, contact the author to discuss an alternative license.
