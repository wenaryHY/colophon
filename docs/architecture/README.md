# Colophon 架构图索引

本目录包含 Colophon 项目的 6 张 `.drawio` 架构图源文件及浏览器快捷入口。

## 快速入口

| 产物 | 说明 |
|------|------|
| [index.html](./index.html) | 🌐 **一键打开所有图表的浏览器查看/编辑链接**（推荐入口） |

> **打开方式**：在文件管理器中双击 `index.html`，或用浏览器打开。每张图提供「在线查看/编辑」按钮，点击即可在 diagrams.net 中查看或编辑。

## 架构图（6 张 `.drawio` 源文件）

| # | 文件 | 内容 |
|---|------|------|
| 01 | [01-overall-architecture.drawio](./01-overall-architecture.drawio) | **整体架构图** — 7 层视图：客户端 → Axum 入口 → 中间件链 → 路由分发 → 业务模块 → 共享基础设施 → 数据/存储 → 后台任务 |
| 02 | [02-request-pipeline.drawio](./02-request-pipeline.drawio) | **请求管道图** — 6 阶段泳道，以 `GET /posts/{slug}` 为例 |
| 03 | [03-plugin-system.drawio](./03-plugin-system.drawio) | **插件系统图** — HookRegistry 分发 + WASM 沙箱（5s 超时 / 10MB 内存） + Hook 事件目录 + WebhookDispatcher |
| 04 | [04-auth-security.drawio](./04-auth-security.drawio) | **认证与安全图** — 凭据提取 → 登录/注册/刷新流程 → 安全机制 → 角色模型 → DB 表 |
| 05 | [05-theme-engine.drawio](./05-theme-engine.drawio) | **主题引擎图** — 渲染管道 → 三层缓存 → 安全（路径穿越三重防御） |
| 06 | [06-data-layer.drawio](./06-data-layer.drawio) | **数据层图** — 连接池+PRAGMA → 核心表 → 备份 → FTS5 → WebP worker → 迁移管理 |
