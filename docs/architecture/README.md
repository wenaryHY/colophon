# Colophon 架构文档

本目录包含对 Colophon 项目的架构梳理成果，分为两部分：**架构图** 与 **针对性优化报告**。

## 快速入口

| 产物 | 说明 |
|------|------|
| [index.html](./index.html) | 🌐 **一键打开所有图表的浏览器查看/编辑链接**（推荐入口） |
| [OPTIMIZATION_REPORT.md](./OPTIMIZATION_REPORT.md) | 📋 针对性优化报告（P0×2 / P1×4 / P2×10 / P3×10） |

> **打开方式**：在文件管理器中双击 `index.html`，或用浏览器打开。每张图提供「在线查看/编辑」按钮，点击即可在 diagrams.net 中查看或编辑。

## 架构图（6 张 .drawio 源文件）

| # | 文件 | 内容 |
|---|------|------|
| 01 | [01-overall-architecture.drawio](./01-overall-architecture.drawio) | **整体架构图** — 7 层视图：客户端 → Axum 入口 → 中间件链 → 路由分发 → 业务模块 → 共享基础设施 → 数据/存储 → 后台任务 |
| 02 | [02-request-pipeline.drawio](./02-request-pipeline.drawio) | **请求管道图** — 6 阶段泳道，以 `GET /posts/{slug}` 为例；标注 P0-1 / P1-2 问题点 |
| 03 | [03-plugin-system.drawio](./03-plugin-system.drawio) | **插件系统图** — HookRegistry 分发 + WASM 沙箱（5s 超时 / 10MB 内存） + Hook 事件目录 + WebhookDispatcher |
| 04 | [04-auth-security.drawio](./04-auth-security.drawio) | **认证与安全图** — 凭据提取 → 登录/注册/刷新流程 → 安全机制 → 角色模型 → DB 表；标注 P0-2 |
| 05 | [05-theme-engine.drawio](./05-theme-engine.drawio) | **主题引擎图** — 渲染管道 → 三层缓存 → 安全（路径穿越三重防御）；标注 P1-2 |
| 06 | [06-data-layer.drawio](./06-data-layer.drawio) | **数据层图** — 连接池+PRAGMA → 核心表 → 备份 → FTS5 → WebP worker → 26 条迁移；标注 P1-1 / P2-8 |

### ⚠️ 关于 PNG 导出

draw.io 桌面版 CLI（v31.1.5）在当前沙箱环境中因 Electron mojo IPC 权限限制（`拒绝访问 0x5`）无法导出 PNG。以下为可用替代方案：

1. **浏览器在线查看**（推荐）：打开 `index.html`，点击对应图表的「在线查看/编辑」按钮。
2. **draw.io 桌面版**：直接用 draw.io Desktop 打开 `.drawio` 源文件，可查看、编辑、导出 PNG/SVG。
3. **VS Code**：安装 `hediet.vscode-drawio` 扩展，可直接在编辑器中查看和编辑 `.drawio` 文件。

## 优化报告摘要

[OPTIMIZATION_REPORT.md](./OPTIMIZATION_REPORT.md) 由 researcher 深度审查 53 个源文件后产出，关键发现：

### 🔴 P0 — 安全漏洞（2 项）
| ID | 问题 | 位置 |
|----|------|------|
| P0-1 | HTML 注入：`span`/`mark` 标签的 style 属性未过滤，可注入恶意 CSS | `src/shared/content/` |
| P0-2 | refresh token 缺少 family 级重放检测，被盗 token 可无限刷新 | `src/modules/auth/service.rs` |

### 🟠 P1 — 性能/正确性（4 项）
| ID | 问题 | 位置 |
|----|------|------|
| P1-1 | SQLite 写入并发：max_connections=5 + VACUUM INTO 阻塞写事务 | `src/lib.rs` / `src/infra/backup/` |
| P1-2 | 主题渲染热路径：每次请求同步 `canonicalize` 阻塞渲染 | `src/modules/theme/engine.rs` |
| P1-3 | `replace_tags` N+1 查询：每篇文章单独查标签 | `src/modules/post/` |
| P1-4 | 媒体列表动态 SQL + LIKE 拼接，无分页优化 | `src/modules/media/` |

### 🟡 P2 — 改进建议（10 项）
OpenAPI 仅覆盖 6 路径、FTS5 软删除触发器缺失、reqwest TLS 实现混用、m018 迁移无回填脚本等。

### 🟢 P3 — 代码质量（10 项）
命名一致性、错误消息 i18n、日志级别规范等小优化。

### 四大改进方向
1. **SQLite 写入并发**：调大连接池 / 改用 `VACUUM` 替代 `VACUUM INTO` / WAL 调优
2. **主题渲染热路径**：canonicalize 结果缓存 / 模板预编译
3. **HTML 净化**：收紧 `span`/`mark` style 白名单
4. **Token 安全**：实现 refresh token family + rotation + 重放检测

---

*本目录所有文件均为只读分析产出，未修改项目源代码。*
