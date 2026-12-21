# Colophon

[![English](https://img.shields.io/badge/lang-English-blue)](README.md)
[![中文](https://img.shields.io/badge/lang-中文-ff6b35)](README.zh-CN.md)

Colophon 是一个基于 Rust 和 SQLite 开发的开源博客与 Headless CMS。它将前台主题、管理后台、REST API、终端工具和 MCP 服务打包在同一个可执行文件里，不需要额外安装 Node.js、独立数据库或反向代理就能直接运行。

![Colophon 文章编辑器](docs/screenshots/editor.png)

[管理仪表盘](docs/screenshots/dashboard.png) · [前台首页](docs/screenshots/home.png) · [手机阅读](docs/screenshots/reader.png)

截图来自本地运行的 Colophon，文章和站点资料为演示数据。

Linux x86_64 默认构建的可执行文件大约 50 MB，压缩后的发行包大约 20 MB，最小部署下的实测空载内存约 25 MB（详见[性能与路线图](#性能与路线图)）。Linux 的 x86_64 与 ARM64 发行包均采用 musl 静态编译和 rustls，不依赖宿主机的 GLIBC 版本和 OpenSSL 动态库，已在 Debian 12、Ubuntu 22.04 和 Rocky Linux 9 精简容器里验证启动。

## 快速开始

前往 [GitHub Releases](https://github.com/wenaryHY/colophon/releases) 下载对应系统的压缩包（附 `.sha256` 校验文件），解压到空目录后运行即可。以下示例适用于 Linux x86_64，运行前请将 `version` 设为发布页上已有的版本标签。

```sh
version=v1.0.1
archive="colophon-$version-linux-x86_64.tar.gz"
url="https://github.com/wenaryHY/colophon/releases/download/$version/$archive"
wget "$url" "$url.sha256" &&
  sha256sum -c "$archive.sha256" &&
  tar -xzf "$archive" --strip-components=1 &&
  ./colophon
```

服务启动后，在浏览器打开 `http://127.0.0.1:2000/admin` 完成初始化（Windows 用户解压 zip 后直接运行 `colophon.exe`）。默认配置、后台界面和默认主题都已经内嵌在程序中，首次启动时会自动在当前目录创建数据库和工作目录。

更多部署示例可以参考 [单二进制博客](examples/single-binary-blog/README.md) 和 [搭配 Astro 的 Headless 用法](examples/headless-astro/README.md)。

### 从源码构建

Rust 工作区位于 `crates/` 和 `src-tauri/`，管理后台前端代码在 `src/admin/ui/`。根目录的 `.colophon.lock` 用于 Schema CLI 变更跟踪，`uploads/` 目录只保留占位文件。相关设计文档见 [终端写作与 MCP 指南](docs/remote.md) 和 [CLI 与 MCP 设计文档](docs/terminal-headless-design.md)。

构建需要 Rust 1.94 及以上版本和 Node.js 22.12 及以上版本（仓库在 Linux x86_64 下的 Cargo 配置默认使用 `mold` 链接器）：

```sh
npm ci --prefix src/admin/ui
npm run build --prefix src/admin/ui
SQLX_OFFLINE=true cargo build --locked --release -p colophon-server --bin colophon
```

编译产物位于 `target/release/`。日常开发可以运行 `npm run dev:watch`，本地完整验收使用 `npm run verify`。

### HTTPS 与存储

HTTPS 可以在 `config/local.toml` 的 `[tls]` 段中配置：设为 `off` 使用普通 HTTP，设为 `acme` 通过 HTTP-01 或 TLS-ALPN-01 自动签发和续期证书，设为 `manual` 则从 `cert_path` 和 `key_path` 加载已有 PEM 文件（参考 [ACME 示例配置](examples/single-binary-blog/config.toml)）。生产环境部署前，请为 `COLOPHON__AUTH__SECRET` 设置独立的随机密钥。

媒体文件默认保存在 SQLite 中（`[storage].driver = "sqlite"`）。如需存放在本地磁盘，可将驱动改为 `local`；如需使用对象存储，请在编译时启用 `--features s3` 并配置兼容 S3 的服务。切换存储驱动前可以先用命令行做一次预演：

```sh
colophon migrate-media --from local --to sqlite --dry-run
```

确认无误后去掉 `--dry-run` 执行迁移，再修改配置中的存储驱动。服务运行期间请使用管理后台的备份功能；如果要直接复制数据库文件，请先正常停止服务，并且留意本地或 S3 媒体、磁盘覆盖文件和自定义 HTML 页面需要另行备份。

服务端支持从本地文件、SQLite BLOB 和可选的 S3 存储流式读取视频。单个 HTTP 字节区间请求只读取所需范围，多区间请求和无法验证的 `If-Range` 请求会回退到完整视频流。配置 S3 直连地址后，播放请求由对象存储或 CDN 处理。

## 架构

```mermaid
flowchart TD
    Router["Axum Router (端口 2000)"]
    Router --> API["/api/v1/*"]
    Router --> Admin["/admin/*"]
    Router --> Public["/* (公开页面)"]

    API --> Auth["JWT / API Key 认证层"]
    Auth --> Handler["业务处理器与 SQLite"]
    Handler --> PreSave["过滤钩子 (保存前)"]
    PreSave --> Commit["数据库提交"]
    Commit --> Action["异步钩子 (非阻塞)"]
    Action --> Downstream["Webhook / 插件 / 邮件"]

    Admin --> SPA["SPA 处理器 (内嵌 React)"]

    Public --> Theme["主题渲染器 (MiniJinja + DB)"]
    Theme --> PreRender["过滤钩子 (渲染前)"]
    PreRender --> HTML["渲染 HTML 并返回响应"]
```

- 后端使用 Rust、Axum 0.8 和 SQLite WAL 模式（通过 `sqlx` 访问）
- 管理后台使用 React 19、TypeScript 和 Vite 8，在构建阶段编译并内嵌进二进制文件
- 认证支持 Argon2id 密码哈希、带刷新令牌的 JWT、Session Cookie 和细粒度权限 API Key
- 模板引擎为 MiniJinja，主题以包含 `theme.toml` 清单和可视化配置项的 ZIP 包形式安装
- 全文搜索基于 SQLite FTS5 虚拟表，内容更新时增量重建索引
- 桌面端可选基于 Tauri 2 打包，在进程内直接运行服务端

## 功能特性

### 内容

| 功能 | 说明 |
|---|---|
| 文章与页面 | 分为文章和独立页面两种内容类型，拥有各自独立的 URL 路径 |
| 中文标题 | 新文章和页面自动生成的 Slug 主体最多 48 个字符，按拼音音节截断。重名时另加后缀，保留自定义地址和历史链接。 |
| 双模式编辑器 | 支持 Tiptap 可视化编辑和 CodeMirror Markdown 源码编辑（包含卡片区块的文章使用可视化编辑） |
| 区块编排 | 首页和已保存页面支持区块排序与 iframe 实时预览，文章内支持提示框、图集、双栏、按钮和文章卡片 |
| 分类与标签 | 支持嵌套分类树和多标签关联 |
| 全文搜索 | 基于 SQLite FTS5，内容变更时自动增量索引 |
| 订阅 | 将站点的 `/rss.xml` 添加到阅读器即可订阅 Atom 1.0，`/feed` 也会跳转到此地址。提供至多 20 条公开内容的摘要，点击原文查看图片和视频。 |
| SEO 支持 | 自动生成 sitemap、robots.txt、OpenGraph 和 JSON-LD 元数据 |
| 统一回收站 | 文章、分类、标签和评论共用回收站，支持恢复与定时清理 |

### 媒体

| 功能 | 说明 |
|---|---|
| 媒体库 | 支持分类管理，底层可选 SQLite BLOB、本地目录或 S3 兼容存储 |
| 默认允许格式 | PNG、JPEG（含 JPG）、WebP、GIF、MP4、WebM、MP3、WAV、OGG；图片上传后自动转码 WebP，MP4 和 WebM 支持 HTTP Range 拖动播放 |
| 按需开启格式 | 可在**站点设置 → 媒体**中开启 SVG、M4A、PDF、ZIP、TXT、MD；SVG 入库前会按安全白名单清洗，文档与压缩包强制按附件下载 |
| 允许全部文件类型 | 默认关闭，开启前需要二次确认；开启后 SVG 依然会清洗，脚本、HTML、XML 和未知类型一律以沙箱附件方式下载，请确认文件安全后再打开 |
| 封面图片 | 每篇文章可单独设置封面并自动生成缩略图 |

### 终端 CLI 与 MCP

| 功能 | 说明 |
|---|---|
| Markdown / Obsidian 推送 | 通过 `colophon post` 和 `colophon media` 直接把本地 Markdown 笔记及关联图片推送到远端站点 |
| 推送回执 | `colophon post push note.md` 显示草稿版本、图片统计、临时预览链接（需权限）和发布命令。脚本使用 `--json` 保留原有输出并跳过预览签发。 |
| 内置 stdio MCP 服务 | 运行 `colophon mcp` 即可作为标准 MCP 服务接入 Claude、Cursor 等 AI 客户端 |
| 细粒度 API Key | 后台支持按需勾选 10 项权限签发 `col_` 前缀密钥（如仅开放草稿读写和媒体上传，不交出发布与删除权限） |
| 静态导出 | 通过 `colophon export` 将文章和媒体导出为静态 JSON，便于对接静态站点生成器 |

### 发布与安全

| 功能 | 说明 |
|---|---|
| 评论与通知 | 内置评论审核队列，支持 WebSocket 实时推送 |
| 生命周期记录 | 记录文章的发布、更新和删除操作历史，并可通过 Webhook 推送到外部服务 |
| 账户与会话安全 | Argon2id 密码哈希（每密码独立盐值）、7 天有效期的 HTTP-only Cookie（支持服务端撤销）以及基于 `governor` 的登录限流 |
| 内容与反垃圾防护 | 用户提交的 HTML 经 `ammonia` 清洗，评论表单内置蜜罐字段，并可选接入 Cloudflare Turnstile |
| 运维与备份 | 单文件部署、一键部署脚本、支持 cron 定时调度的本地快照备份与还原，以及带旧版兼容过渡的 `/api/v1/` 接口 |

### 管理后台

| 功能 | 说明 |
|---|---|
| 响应式界面 | 三断点侧边栏布局，移动端自动切换为卡片式列表 |
| 实时预览 | 支持内联、弹窗和新标签页三种草稿预览模式，预览链接绑定修订版本并附带 `no-store` 与 `noindex` 响应头 |
| 主题配置 | 根据主题清单自动生成颜色、布局和文案的可视化配置面板 |
| 多语言界面 | 管理后台支持中英文切换 |

## 扩展机制

除了直接调用 REST API，Colophon 提供 Webhook 和 WebAssembly 插件两种扩展方式。

### Webhook

```mermaid
flowchart LR
    Colophon["Colophon"] -->|"post.after_publish (HTTP POST + JSON)"| Target["外部服务 (触发重建 / 通知 / 索引 / 归档)"]
```

在管理后台填写接收地址后，文章发布、更新等生命周期事件会自动向目标地址发送 JSON 格式的 HTTP POST 请求，内置重试、并发控制和投递日志。详细说明见 [Webhook 指南](docs/webhook-guide.md)。

### WebAssembly 插件

```mermaid
flowchart LR
    AdminUI["管理后台"] --> Core["Colophon 核心"]
    Core <-->|"Extism SDK"| Plugin["Plugin.wasm (沙箱隔离)"]
    Plugin --> Hooks["handle_hook(): 过滤或异步钩子"]
    Plugin --> Settings["plugin.toml ([[settings]]): 自定义运行配置"]
```

在 `plugins/<id>/` 下放入 `plugin.toml` 和 `plugin.wasm`，目录名须与清单中的 `[plugin].id` 一致。重启 Colophon 后即可在后台启用插件。Extism 沙箱默认有以下限制。

- 默认禁止访问网络和宿主机文件系统
- 单次执行限制最大内存 10 MiB，超时上限 5 秒
- 支持注册同步的过滤钩子（修改数据）和异步的操作钩子（不阻塞主流程）

插件可以直接在管理后台随时启用或禁用，开发文档见 [插件指南](docs/plugin-guide.md)。

## 性能与路线图

在 Linux 最小部署环境下，服务进程的空载常驻内存（RSS）不超过 64 MB 即视为通过验收（按 1 MB = 1,000,000 字节计算），将空载内存进一步压低到 20 MB 以内仍是长期优化方向。实际占用会随系统环境、配置和启用的功能有所不同，测试方法见 [基准数据与测量说明](crates/colophon-server/benches/BASELINE.md)。

在无插件的生产模式实测中，Linux x86_64 可执行文件约 50.5 MB，`.tar.gz` 压缩包约 20.4 MB；在 Debian 12 精简环境和 WSL2 Debian 上连续采样（覆盖首次启动、发文、重启以及访问首页和文章），空载 RSS 稳定在 23.5～27.2 MB 之间。如果加载了示例 Wasm 插件，冷缓存发文后的空载 RSS 曾达到 70.9 MB，重启并浏览页面后回落至 33.7 MB（以上数值均不包含请求处理期间的瞬时峰值）。

后续版本计划推进以下工作：

- Wasm 插件实例复用、多语言文章与页面支持，以及更完善的桌面端打包

## 静态导出

```sh
colophon export --output ./static-data
```

导出目录包含 `posts.json` 和媒体文件，可直接提供给静态站点生成器使用；也可以参考 [Astro REST 示例](examples/headless-astro/README.md)，在构建阶段直接通过 API 拉取文章。

## 社区

- 问题反馈：[GitHub Issues](https://github.com/wenaryHY/colophon/issues)
- 参与贡献：[贡献指南](CONTRIBUTING.zh-CN.md)
- 交流讨论：[GitHub Discussions](https://github.com/wenaryHY/colophon/discussions)
- 安全漏洞报告：请勿在公开 Issue 中披露，详见 [SECURITY.md](SECURITY.md)

欢迎提交 Pull Request，本地环境搭建和完整开发流程请查阅 [贡献指南](CONTRIBUTING.zh-CN.md)。

<details>
<summary>从旧版升级说明</summary>

从 **v1.0.0** 起，系统只接受以 `col_` 开头的 API 密钥。如果你沿用旧版测试数据库，升级后请在管理后台重新签发密钥，并同步更新 CLI、MCP 客户端和 CI 中的环境变量。

</details>

## 许可证

从 v1.0.0 起采用 **AGPLv3** 许可证，完整条款见 [LICENSE](LICENSE)。

你可以在 AGPLv3 条款下免费自托管 Colophon。如果计划将其作为商业 SaaS 提供且不公开修改后的源码，请联系作者协商其他授权方式。
