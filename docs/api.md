# Colophon REST API

> 版本：`v1`（稳定前缀 `/api/v1/`，legacy `/api/` 已摘除）
> 适用：Colophon v1.0+
> 完整交互式定义：非生产环境启动后访问 `/api/docs`（Swagger UI）

---

## 一、基础

| 项 | 值 |
|---|---|
| Base URL | `http://<host>:<port>/api/v1`（默认端口 `2000`） |
| 内容类型 | `application/json` |
| 字符编码 | UTF-8 |

Swagger UI 仅在**非生产环境**挂载（生产环境自动关闭，避免泄露端点）。同时提供 OpenAPI JSON：`/api-docs/openapi.json`。

---

## 二、认证

Colophon 支持两种认证方式，可任选其一。

### 2.1 Session Cookie（管理后台使用）

登录成功后由服务端下发 **HttpOnly Cookie**，浏览器自动携带。

```bash
curl -c cookies.txt -X POST http://localhost:2000/api/v1/auth/login \
  -H "Content-Type: application/json" \
  -d '{"username":"admin","password":"your-password"}'
```

后续请求携带 Cookie：

```bash
curl -b cookies.txt http://localhost:2000/api/v1/admin/posts
```

### 2.2 API Key（headless / 脚本场景）

通过 `X-API-Key` 请求头传递：

```bash
curl -H "X-API-Key: colo_xxxxxxxxxxxxxxxx" \
  http://localhost:2000/api/v1/admin/posts
```

权限等级由创建 API Key 时的 `permissions` 字段决定：

| permissions | 映射角色 | 可用范围 |
|---|---|---|
| `read_only` | Member | 仅 `GET` 路由 |
| `read_write` | Admin | 全部路由，含 `/api/v1/admin/*` |

说明：

- API Key 以 **SHA-256 hash** 存储，服务端不保存明文，创建时仅展示一次
- 支持设置 `expires_at` 过期时间，过期后自动拒绝
- 每次成功调用会更新 `last_used_at`

### 2.3 免认证端点

以下端点无需任何凭据：

- `GET /api/v1/health`
- `GET /api/v1/version`
- `GET /api/v1/turnstile-config`
- `GET /api/v1/setup/status`
- `POST /api/v1/setup/initialize`

---

## 三、统一响应格式

所有 JSON 响应使用同一包装结构：

```json
{
  "code": 0,
  "message": "ok",
  "data": { },
  "request_id": "b3f1c2d4-..."
}
```

| 字段 | 类型 | 说明 |
|---|---|---|
| `code` | int | `0` 表示成功，非 `0` 为错误码（见第六节） |
| `message` | string | 成功为 `ok`，失败为可读错误信息 |
| `data` | any \| null | 业务数据，失败时为 `null` |
| `request_id` | string | 链路追踪 ID，同时通过 `x-request-id` 响应头返回 |

`request_id` 用于串联日志——排查问题时请提供该值。

---

## 四、分页

列表类接口支持 `page` 与 `page_size` 查询参数：

| 参数 | 默认值 | 上限 | 说明 |
|---|---|---|---|
| `page` | `1` | — | 小于 `1` 会被修正为 `1` |
| `page_size` | `10` | `100` | 超出上限会被收敛到 `100` |

分页响应结构：

```json
{
  "code": 0,
  "message": "ok",
  "data": {
    "items": [],
    "pagination": { "page": 1, "page_size": 10, "total": 42 }
  },
  "request_id": "..."
}
```

---

## 五、限流

基于客户端 IP（`ForwardedIpExtractor`，需正确配置可信代理）。

| 接口组 | 限流规则 |
|---|---|
| `POST /api/v1/auth/register` | 每秒 1 次，突发 3 次 |
| `POST /api/v1/auth/login` | 每 10 秒 1 次，突发 3 次（Argon2 为 CPU 密集型） |
| 其余 `/api/v1/*` | 每秒 10 次，突发 50 次 |

超出限制返回 `42900`，响应头包含重试提示。

---

## 六、错误码

`code` 为 `0` 即成功。错误码按 HTTP 状态分类：

| code | 含义 |
|---|---|
| `40000` | 请求格式错误 |
| `40001` | 参数校验失败 |
| `40100` | 未认证 |
| `40101` | 凭据错误（用户名或密码错误） |
| `40102` | Token 已过期 |
| `40300` | 无权限访问该资源 |
| `40400` | 路由不存在 |
| `40401` | 资源不存在 |
| `40900` | 资源冲突 |
| `40901` | 资源已存在（如 slug 重复） |
| `42900` | 请求过于频繁 |
| `50000` | 服务器内部错误 |
| `50001` | 数据库错误 |
| `50002` | 配置错误 |

HTTP 状态码与 `code` 前缀对应（如 `40401` 对应 HTTP 404）。

---

## 七、端点一览

### 7.1 系统与初始化

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/health` | 健康检查。**始终返回 200**，数据库异常通过 `status`/`db` 字段表达，避免触发 5xx 告警 |
| `GET` | `/api/v1/version` | 返回服务名与版本号 |
| `GET` | `/api/v1/turnstile-config` | 获取 Cloudflare Turnstile 站点配置 |
| `GET` | `/api/v1/setup/status` | 查询安装向导进度 |
| `POST` | `/api/v1/setup/initialize` | 执行初始化 |

健康检查响应示例：

```bash
curl http://localhost:2000/api/v1/health
```

```json
{ "status": "ok", "db": "ok" }
```

### 7.2 认证

| 方法 | 路径 | 说明 |
|---|---|---|
| `POST` | `/api/v1/auth/register` | 注册（受 `allow_register` 设置控制） |
| `POST` | `/api/v1/auth/login` | 登录，下发 Session Cookie |
| `POST` | `/api/v1/auth/logout` | 登出，服务端撤销会话 |
| `POST` | `/api/v1/auth/refresh` | 刷新 Token（支持轮换） |

### 7.3 公开内容

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/posts` | 文章列表（分页，支持 `keyword`/`category_id`/`tag_id` 过滤） |
| `GET` | `/api/v1/posts/{slug}` | 按 slug 获取单篇 |
| `GET` | `/api/v1/search` | 全文搜索（SQLite FTS5） |
| `GET` | `/api/v1/categories` | 分类列表 |
| `GET` | `/api/v1/tags` | 标签列表 |
| `GET` | `/api/v1/themes/active` | 当前激活主题 |

### 7.4 当前用户

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/me` | 当前登录用户信息 |
| `PATCH` | `/api/v1/me/profile` | 更新个人资料 |
| `PATCH` | `/api/v1/me/password` | 修改密码 |
| `GET` | `/api/v1/me/comments` | 我的评论列表 |
| `DELETE` | `/api/v1/me/comments/{id}` | 删除自己的评论 |

### 7.5 文章与页面管理（Admin）

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/admin/posts` | 后台文章列表（支持按 `status`/`content_type` 过滤） |
| `POST` | `/api/v1/admin/posts` | 创建文章 |
| `GET` | `/api/v1/admin/posts/{id}` | 获取单篇（含草稿） |
| `PATCH` | `/api/v1/admin/posts/{id}` | 更新文章 |
| `DELETE` | `/api/v1/admin/posts/{id}` | 移入回收站 |
| `POST` | `/api/v1/admin/pages/upload` | 上传自定义 HTML 页面 |
| `GET` | `/api/v1/admin/posts/{id}/revisions` | 修订历史列表（不含正文全文，仅元数据与长度） |
| `GET` | `/api/v1/admin/posts/{id}/revisions/{rev_id}` | 修订详情（含完整 `content_md` / `content_html`） |
| `POST` | `/api/v1/admin/posts/{id}/revisions/{rev_id}/restore` | 回滚到指定修订 |

文章核心字段（详见 OpenAPI schema）：`title`、`slug`、`excerpt`、`content_md`、`content_html`、`cover_media_id`、`status`、`visibility`、`category_id`、`allow_comment`、`pinned`、`published_at`、`scheduled_at`。

**修订历史语义**：

- 每次保存且 `content_md` **实际发生变化**时，自动记录**变更前**的快照（含 `content_html`，回滚无需重新渲染）
- 保留数量由设置项 `post_revision_max_count` 控制，默认 `10`，`0` 表示不限；超出上限按 FIFO 修剪
- 回滚会**先把当前内容存档为一个新修订**，再用目标版本覆盖当前文章 —— 因此回滚本身可被再次回滚撤销
- 列表接口只返回元数据与内容长度，不返回正文全文，避免一次性加载大量数据

### 7.6 评论管理（Admin）

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/posts/{slug}/comments` | 获取某文章的评论 |
| `POST` | `/api/v1/posts/{slug}/comments` | 发表评论 |
| `GET` | `/api/v1/admin/comments` | 评论审核队列 |
| `POST` | `/api/v1/admin/comments/{id}/approve` | 通过 |
| `POST` | `/api/v1/admin/comments/{id}/reject` | 拒绝 |
| `DELETE` | `/api/v1/admin/comments/{id}` | 移入回收站 |
| `POST` | `/api/v1/admin/comments/{id}/restore` | 恢复 |
| `DELETE` | `/api/v1/admin/comments/{id}/purge` | 彻底删除 |

### 7.7 媒体管理（Admin）

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/admin/media` | 媒体列表 |
| `POST` | `/api/v1/admin/media` | 上传媒体（multipart，支持图片与音频） |
| `GET` | `/api/v1/admin/media/{id}` | 获取媒体详情 |
| `PATCH` | `/api/v1/admin/media/{id}` | 重命名 |
| `PATCH` | `/api/v1/admin/media/{id}/category` | 修改所属分类 |
| `DELETE` | `/api/v1/admin/media/{id}` | 删除媒体 |
| `GET`/`POST` | `/api/v1/admin/media/categories` | 媒体分类列表 / 创建 |
| `PATCH`/`DELETE` | `/api/v1/admin/media/categories/{id}` | 修改 / 删除分类 |

### 7.8 主题管理（Admin）

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/admin/themes` | 主题列表 |
| `GET` | `/api/v1/admin/themes/{slug}/detail` | 主题详情（含配置项定义） |
| `PATCH` | `/api/v1/admin/themes/{slug}/config` | 保存主题配置 |
| `POST` | `/api/v1/admin/themes/upload` | 上传主题 ZIP |
| `POST` | `/api/v1/admin/themes/{slug}/activate` | 激活主题 |
| `DELETE` | `/api/v1/admin/themes/{slug}` | 删除主题 |
| `POST` | `/api/v1/preview/content` | 预览内容渲染结果 |
| `POST` | `/api/v1/preview/theme` | 预览主题效果 |

### 7.9 站点设置（Admin）

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/admin/settings` | 获取设置 |
| `PATCH` | `/api/v1/admin/settings` | 更新单项设置 |
| `PATCH` | `/api/v1/admin/settings/batch` | 批量更新设置 |
| `GET` | `/api/v1/admin/sysinfo` | 系统信息（内存、磁盘等） |

### 7.10 备份与恢复（Admin）

| 方法 | 路径 | 说明 |
|---|---|---|
| `POST` | `/api/v1/admin/backup` | 立即创建备份（ZIP：数据库 + 媒体） |
| `GET` | `/api/v1/admin/backup/list` | 备份列表 |
| `GET` | `/api/v1/admin/backup/{id}` | 下载备份 |
| `DELETE` | `/api/v1/admin/backup/{id}` | 删除备份 |
| `POST` | `/api/v1/admin/backup/restore` | 从备份恢复 |
| `POST` | `/api/v1/admin/backups/{id}/merge-restore` | 合并式恢复 |
| `GET` | `/api/v1/admin/backup/schedule` | 获取定时备份计划 |
| `PATCH` | `/api/v1/admin/backup/schedule` | 更新定时计划 |

### 7.11 回收站（Admin）

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/admin/trash` | 回收站列表（文章 / 分类 / 标签 / 评论统一） |
| `POST` | `/api/v1/admin/trash/{item_type}/{id}/restore` | 恢复 |
| `DELETE` | `/api/v1/admin/trash/{item_type}/{id}` | 彻底删除 |
| `POST` | `/api/v1/admin/trash/purge-expired` | 清理已过期项 |

### 7.12 插件管理（Admin）

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/admin/plugins` | 插件列表（扫描 `plugins/*.wasm`） |
| `POST` | `/api/v1/admin/plugins/{name}/toggle` | 启用 / 禁用 |
| `GET` | `/api/v1/admin/plugins/{name}/settings` | 获取插件配置 |
| `PUT` | `/api/v1/admin/plugins/{name}/settings` | 更新插件配置 |
| `GET` | `/api/v1/admin/plugins/slots` | 插件渲染插槽列表 |

### 7.13 Webhook（Admin）

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/admin/webhooks` | Webhook 列表 |
| `POST` | `/api/v1/admin/webhooks` | 创建 Webhook |
| `GET` | `/api/v1/admin/webhooks/{id}` | 获取详情 |
| `PATCH` | `/api/v1/admin/webhooks/{id}` | 更新 |
| `DELETE` | `/api/v1/admin/webhooks/{id}` | 删除 |
| `GET` | `/api/v1/admin/webhooks/{id}/deliveries` | 投递记录 |

Webhook 目标地址受 **SSRF 防护**约束：内网地址、回环地址与 DNS rebinding 会被拒绝。详见 `docs/webhook-guide.md`。

### 7.14 API Key 管理（Admin）

| 方法 | 路径 | 说明 |
|---|---|---|
| `GET` | `/api/v1/admin/api-keys` | API Key 列表 |
| `POST` | `/api/v1/admin/api-keys` | 创建（响应中返回一次明文） |
| `PATCH` | `/api/v1/admin/api-keys/{id}` | 更新 |
| `DELETE` | `/api/v1/admin/api-keys/{id}` | 吊销 |

---

## 八、前台页面路由

以下路由返回 HTML 而非 JSON，由 MiniJinja 主题渲染：

| 路径 | 说明 |
|---|---|
| `/` | 首页 |
| `/posts/{slug}` | 文章详情 |
| `/pages/{slug}` | 自定义页面 |
| `/categories`、`/categories/{slug}` | 分类归档 |
| `/tags`、`/tags/{slug}` | 标签归档 |
| `/author/{username}` | 作者归档 |
| `/search` | 搜索页 |
| `/profile`、`/register` | 个人中心 / 注册页 |
| `/sitemap.xml`、`/robots.txt` | SEO（自动生成） |
| `/rss.xml`、`/feed` | RSS 订阅 |
| `/admin/*` | 管理后台 SPA 入口 |

---

## 九、WebSocket

| 路径 | 说明 |
|---|---|
| `/ws/admin` | 管理端实时事件（新评论待审核等） |
| `/ws/public` | 公开端实时事件 |

通过 Nginx 反代时需放行 `Upgrade` / `Connection` 头，参见 `docs/PRODUCTION_HARDENING.md`。

---

## 十、完整示例

使用 API Key 发布一篇文章：

```bash
# 1. 创建文章（草稿）
curl -X POST http://localhost:2000/api/v1/admin/posts \
  -H "X-API-Key: colo_xxxxxxxxxxxxxxxx" \
  -H "Content-Type: application/json" \
  -d '{
    "title": "Hello Colophon",
    "slug": "hello-colophon",
    "content_md": "# Hello\n\n第一篇文章。",
    "status": "draft"
  }'

# 2. 发布
curl -X PATCH http://localhost:2000/api/v1/admin/posts/{id} \
  -H "X-API-Key: colo_xxxxxxxxxxxxxxxx" \
  -H "Content-Type: application/json" \
  -d '{ "status": "published" }'

# 3. 验证
curl http://localhost:2000/api/v1/posts/hello-colophon
```

---

## 十一、相关文档

- 插件开发：`docs/plugin-guide.md`
- Webhook 配置：`docs/webhook-guide.md`
- 主题开发：`docs/theme-guide.md`
- 生产部署：`docs/PRODUCTION_HARDENING.md`
- 交互式定义：启动服务后访问 `/api/docs`（仅非生产环境）
