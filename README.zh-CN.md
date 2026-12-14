# Colophon

[![English](https://img.shields.io/badge/lang-English-blue)](README.md)
[![中文](https://img.shields.io/badge/lang-中文-ff6b35)](README.zh-CN.md)

Colophon 是自托管 CMS，可运行带主题的博客，也可为 Headless 站点提供内容。一个可执行文件同时提供前台、管理后台和 REST API，并使用 SQLite WAL。运行服务无需 Node.js、独立数据库或反向代理。

Linux x86_64 默认构建的可执行文件**约 50 MB**，下载压缩包**约 20 MB**。最小部署下实测空闲常驻内存（RSS）**约 25 MB**。[查看测量方法](#性能与路线图)

Linux x86_64 和 ARM64 发布构建使用静态 musl 与 rustls。打包时检查 ELF 解释器、动态依赖和 glibc 版本符号，并在 Debian 12、Ubuntu 22.04 和 Rocky Linux 9 容器中验证启动。

## 快速开始

从 [GitHub Releases](https://github.com/wenaryHY/colophon/releases) 下载平台压缩包。把可执行文件解压到空目录，在该目录启动，然后打开 `http://127.0.0.1:2000/admin` 完成首装。默认配置、后台构建产物和默认主题均内嵌，首次启动会创建数据库和工作目录。

- [单二进制博客](examples/single-binary-blog/README.md)
- [Headless CMS 与 Astro](examples/headless-astro/README.md)

### 从源码构建

Rust 工作区成员位于 `crates/` 和 `src-tauri/`。根目录下的 `src/admin/ui/` 存放管理后台前端源码。`.colophon.lock` 用于 Schema CLI 变更跟踪，`uploads/` 仅跟踪占位文件。[架构图](docs/assets/) · [终端写作与 MCP 指南](docs/remote.md) · [CLI 与 MCP 设计草案](docs/terminal-headless-design.md)

需要 Rust 1.94 及以上版本和 Node.js 22.12 及以上版本。仓库的 Linux x86-64 Cargo 配置使用 `mold` 链接器。

```sh
npm ci --prefix src/admin/ui
npm run build --prefix src/admin/ui
SQLX_OFFLINE=true cargo build --locked --release -p colophon-server --bin colophon
```

可执行文件位于 `target/release/`。开发时可运行 `npm run dev:watch`，全量本机验收使用 `npm run verify`。

### HTTPS 与存储

在 `config/local.toml` 中设置 `[tls]`。`off` 使用 HTTP。`acme` 使用 HTTP-01 或 TLS-ALPN-01 签发和续期证书。`manual` 从 `cert_path` 和 `key_path` 加载 PEM 文件。生产环境请为 `COLOPHON__AUTH__SECRET` 设置独立随机密钥。[ACME 示例配置](examples/single-binary-blog/config.toml)

媒体默认使用 `SqliteBlobStorage`（`[storage].driver = "sqlite"`）。`local` 使用上传目录。`s3` 需要兼容 S3 的服务以及启用 `--features s3` 构建的二进制。

```sh
colophon migrate-media --from local --to sqlite --dry-run
```

去掉 `--dry-run` 执行复制，再将存储驱动配置为目标驱动。运行期间使用后台备份功能。直接复制数据库文件前请先正常停止 Colophon。仅复制数据库时，本地或 S3 媒体、磁盘覆盖和自定义 HTML 页面需另行保存。

## 架构

```
                  ┌──────────────────────────────────┐
                  │      Axum Router（端口 2000）      │
                  └──────────────┬───────────────────┘
         ┌───────────────────────┼──────────────────────┐
         │                       │                      │
    /api/v1/*               /admin/*               /*（公开）
         │                       │                      │
   JWT / API Key          SPA 处理器            主题渲染器
    认证层              （React，内嵌）        （MiniJinja + DB）
         │                       │                      │
   处理器 -- SQLite            --           过滤钩子（预渲染）
         │                                          │
   过滤钩子（预保存）                          渲染 HTML
         │                                          │
   DB 提交                                     响应
         │
   操作钩子（即发即弃）
         │
   Webhook / 插件 / 邮件
```

- **后端：** Rust + Axum 0.8 + SQLite WAL 模式（通过 `sqlx`）
- **前端：** React 19 + TypeScript + Vite 8，构建时编译并内嵌
- **认证：** Argon2id 密码哈希，JWT 含刷新令牌，Session Cookie，API Key
- **模板：** MiniJinja 引擎；主题为包含 `theme.toml` 清单和可视化配置面板的 ZIP 归档
- **搜索：** SQLite FTS5 虚拟表，内容变更时增量重建
- **桌面端：** Tauri 2（可选），在桌面进程内运行服务端

## 功能特性

### 内容

| 功能 | 描述 |
|---|---|
| 双内容类型 | 文章和页面，各自独立的 URL 命名空间 |
| 双模式编辑器 | Tiptap 可视化编辑与 CodeMirror Markdown 源码。含卡片的文章使用可视化编辑 |
| 区块编排 | 首页和已保存页面支持排序及 iframe 预览，文章支持提示框、图集、双栏、按钮与文章卡片 |
| 层级分类 | 嵌套分类树，支持多标签关联 |
| 全文搜索 | SQLite FTS5，内容变更时增量索引 |
| SEO 工具集 | 自动生成 sitemap、robots.txt、OpenGraph 和 JSON-LD 元数据 |
| 统一回收站 | 文章、分类、标签、评论共用回收站，定时清理 |

### 媒体

| 功能 | 描述 |
|---|---|
| 媒体库 | 支持分类管理和 SQLite BLOB、本地目录或 S3 兼容存储 |
| 默认上传格式 | PNG、JPEG（含 JPG）、WebP、GIF、MP4、WebM、MP3、WAV、OGG |
| 按需开启 | 在**站点设置 → 媒体**中勾选 SVG、M4A、PDF、ZIP、TXT、MD。SVG 在入库前清洗，文档与压缩包按附件下载。 |
| 允许全部文件类型 | 默认关闭，开启需要二次确认。SVG 仍会清洗，脚本、HTML、XML 和未知类型强制以沙箱附件下载。请自行核验文件安全性后再打开。 |
| 封面图片 | 每篇文章可设封面，自动生成缩略图 |

### 发布

| 功能 | 描述 |
|---|---|
| 评论系统 | 审核队列，WebSocket 实时推送 |
| Webhook 回调 | 文章生命周期事件触发 HTTP POST，含重试和超时机制 |
| 文章生命周期追踪 | 发布、更新、回收等操作的操作历史记录 |

### 安全

| 功能 | 描述 |
|---|---|
| 密码哈希 | Argon2id，每密码随机盐值 |
| 会话管理 | HTTP-only Cookie，7 天过期，服务端可撤销 |
| 暴力破解防护 | 通过 `governor` 实现登录速率限制 |
| 内容净化 | 用户提交的 HTML 通过 `ammonia` 清洗 |
| 垃圾评论防护 | 内置蜜罐字段 + 可选 Cloudflare Turnstile |

### DevOps

| 功能 | 描述 |
|---|---|
| 单二进制部署 | 复制可执行文件即可启动 |
| 一键部署脚本 | 构建、上传、备份 DB、重启服务、健康检查 |
| 备份与恢复 | 本地快照，一键还原，cron 定时调度 |
| API 版本化 | `/api/v1/` 稳定路由，旧版兼容过渡 |

### 管理后台 UX

| 功能 | 描述 |
|---|---|
| 现代技术栈 | React 19 + TypeScript + Vite 8，构建时内嵌 |
| 响应式设计 | 三断点侧边栏，移动端卡片化表格布局 |
| 实时预览 | FAB 浮动按钮触发，支持 inline / modal / 新标签页三种预览模式 |
| 主题配置 | 每款主题的可视化配置面板（颜色、布局、文本选项） |
| i18n | 管理后台支持多语言 |

## 扩展

Colophon 提供两条扩展路径，针对不同技术投入水平设计。

### Webhook（零代码）

```
 ┌──────────┐   post.after_publish    ┌──────────────┐
 │ Colophon │ ──────────────────────► │  你的服务     │
 └──────────┘   HTTP POST + JSON      └──────────────┘
                                         （重建、通知、
                                          索引、归档……）
```

在管理后台配置 Webhook URL。Colophon 在每次文章生命周期事件时发送带 JSON 载荷的 HTTP POST。内置重试逻辑、并发控制和投递日志。参见 [Webhook 指南](docs/webhook-guide.md)。

### 插件（WebAssembly，动态沙箱）

```
 ┌──────────┐
 │ Colophon │
 │          │    Extism SDK
 │ ┌──────┐ │   ┌─────────────┐
 │ │ 核心 │◄┼───┤ 插件.wasm   │   hooks()           -- 生命周期过滤/操作钩子
 │ └──────┘ │   │ （沙箱隔离） │   settings()        -- 自定义运行时配置
 │          │   └─────────────┘
 │ 管理后台 │
 └──────────┘
```

插件是预编译的 WebAssembly (`.wasm`) 模块，从 `plugins/` 目录中自动发现。它们通过 **Extism** 引擎在安全的 WebAssembly 沙箱内动态运行，无需重新编译 Rust 二进制文件。

每个插件都受到严格的隔离保护：
- **零网络/文件系统访问** —— 默认禁用网络和文件系统访问。
- **资源限制** —— 限制最大内存占用（最大 10 MB）和执行超时（最大 5 秒）。
- **Hook 机制** —— 可以注册过滤钩子（Filter hooks，同步执行并修改数据）和操作钩子（Action hooks，即发即弃，非阻塞），在运行时动态扩展系统逻辑。

可在管理后台中即时启用或禁用插件。参见 [插件指南](docs/plugin-guide.md)。

## 性能与路线图

在 Linux 最小化部署下，服务进程的空闲常驻内存（RSS）**不超过 64 MB** 即通过验收（1 MB = 1,000,000 字节）。将空闲 RSS 降至 20 MB 以下仍是长期优化目标。实测值受平台、配置和启用功能影响。[基准数据和方法](crates/colophon-server/benches/BASELINE.md)

[fc7f574 的 Linux x86_64 构建](https://github.com/wenaryHY/colophon/actions/runs/49128681726) 实测可执行文件为 **50.47 MB**，`.tar.gz` 压缩包为 **20.36 MB**。在 WSL2 Debian 上以生产模式运行，未加载插件，60 次空闲 RSS 采样范围为 **23.51～27.20 MB**。测试覆盖首次启动、发文、重启、访问首页和文章四种场景。每个场景静置 15 秒后，每隔 2 秒采样一次，共 15 次。

[早期版本 d2e3ab5 的插件测试](https://github.com/wenaryHY/colophon/actions/runs/49031044925) 启用了示例 Wasm 插件并使用 18 个逻辑 CPU，冷缓存发文后空闲 RSS 为 70.93 MB，重启并浏览页面后为 33.72 MB。以上数据不含工作负载瞬时峰值。

后续计划包括复用 Wasm 实例、支持多语言文章与页面，以及完善桌面打包。

## 静态导出

```sh
colophon export --output ./static-data
```

可在静态站点生成器中读取导出的 `posts.json` 与媒体文件，也可参考 [Astro REST 示例](examples/headless-astro/README.md)，在构建时通过 API 获取文章。

## 社区

- **Issues**: [github.com/wenaryHY/colophon/issues](https://github.com/wenaryHY/colophon/issues)
- **参与贡献**: [CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md)
- **Discussions**: [github.com/wenaryHY/colophon/discussions](https://github.com/wenaryHY/colophon/discussions)

欢迎提交 Pull Request。环境搭建说明和完整工作流见 [贡献指南](CONTRIBUTING.zh-CN.md)。

<details>
<summary>从旧版升级</summary>

**v1.0.0** 仅接受以 `col_` 开头的 API 密钥。升级后请在后台重新签发密钥，并更新 CLI、MCP 和 CI 使用的环境变量。

</details>

## 许可证

**AGPLv3**（从 v1.0.0 起）。见 [LICENSE](LICENSE)。

你可以根据 AGPLv3 条款免费自托管 Colophon。如果你希望将 Colophon 作为商业 SaaS 提供而不公开你的修改，请联系作者讨论替代许可。
