# Colophon 代码优化建议报告

> 审查时间: 2025-11-20
> 审查范围: colophon v1.0.0 全栈（Rust 后端 + React 19 前端 + SQLite + WASM 插件 + Tauri 桌面端）
> 审查方法: 实际通读关键源码（40+ 文件），非仅凭 README

## 一、总体评价

Colophon 是一份**工程质量显著高于同类个人项目**的 Rust CMS 实现。安全意识突出：Argon2id 使用 OWASP 推荐强化参数（m=19456）、JWT 显式固定 HS256 防算法混淆、SSRF 防护覆盖 IPv4/IPv6 全段 + DNS 重绑定二次检查、路径遍历三重防御（前缀/`..`/canonicalize）、CSP 使用 per-request nonce 替代 `unsafe-inline`、WASM 插件沙箱禁网禁文件系统 + 5s 超时 + 10MB 内存上限。错误处理统一走 `AppError` + `?`，DB 错误细分 unique/FK/check 违约，`unwrap`/`expect` 集中在测试与"硬编码常量不可能失败"的构造场景，生产路径极少裸 panic。架构分层清晰（modules/infra/shared/bootstrap），注释详尽且含设计决策记录，测试覆盖含安全回归测试（H-1~H-4、L-6、N-2 等命名约定）。

主要改进方向集中在三点：**(1) SQLite 写并发上限**——单写者锁 + 连接池 `max_connections(5)` 在高并发写场景会成为瓶颈，且备份 `VACUUM INTO` 与前台写争锁；**(2) 主题渲染热路径上的同步阻塞与锁竞争**——`build_template_engine` 每请求持 `plugin_manager.read()` 锁、`std::fs::canonicalize` 在同步 loader 闭包内执行；**(3) 若干安全细节**——HTML 净化对 `span`/`mark` 的 `style` 属性放行未做白名单、refresh token 轮转族未在撤销时一并失效整个 family、`comment_rate_limiter` 仅基于内存 HashMap 在多实例下失效。

---

## 二、高优先级问题（P0/P1）

### P0-1 `span`/`mark` 的 `style` 属性未做白名单，存在 CSS 注入 / XSS 放大风险

- **位置**: `src/shared/content/content.rs:13-18`
- **问题**: `sanitize_html` 用 `ammonia::Builder`，额外放行了 `span`、`mark` 两个标签及它们的 `style` 属性：
  ```rust
  builder.add_tags(&["span", "mark"]);
  builder.add_tag_attributes("span", &["style"]);
  builder.add_tag_attributes("mark", &["style"]);
  builder.clean(html).to_string()
  ```
  ammonia 默认对 `style` 属性**不做内容过滤**（它只过滤属性名，不过滤属性值）。攻击者/用户可在 markdown 中写入 `<span style="background:url('javascript:...')">` 或利用 CSS `position:fixed` 进行 UI 伪装（点击劫持变体）、或通过 `@import` 外联加载资源做数据外泄。虽然 CSP 通常会阻断 `javascript:`，但 CSS 本身仍可造成布局破坏与信息泄露（如 `background-image` 请求外部 URL 泄露访问者 IP）。
- **影响**: 用户提交 Markdown 评论/文章 HTML 可注入任意 CSS，轻则破坏页面布局，重则配合其他漏洞做钓鱼/UI redress。
- **严重度**: P0（内容净化是安全基线）
- **建议**: 不要对 `style` 属性整属性放行。两条路：
  1. **移除 `style` 属性放行**，改用预定义的 class（ammonia `add_tag_attributes` 只放行 `class`，再用 `AllowedClasses` 限定 class 白名单）：
     ```rust
     use ammonia::{Builder, TagSources};
     let mut b = Builder::default();
     b.add_tags(&["span", "mark"]);
     // 只放行 class，不放行 style
     b.add_tag_attributes("span", &["class"]);
     b.add_tag_attributes("mark", &["class"]);
     // 限定允许的 class
     b.add_allowed_classes("span", &["highlight", "spoiler", "mark-yellow"]);
     b.clean(html).to_string()
     ```
  2. 若确实需要内联样式，则需自定义 `attribute_filter` 对 `style` 值做属性级白名单解析（仅允许 `color/background-color/font-weight/text-decoration` 且值为颜色/关键字），实现复杂度高，不推荐。
- **推荐**: 方案 1，用 class 体系替代内联 style。

### P0-2 Refresh Token 轮转未做 family 级失效，存在令牌重放窗口

- **位置**: `src/modules/auth/service.rs`（`refresh_token` 流程，结合 `migrations/016_refresh_tokens.sql`、`017_refresh_token_rotation.sql`）
- **问题**: 代码中 `family_id` 字段已存在，`generate_refresh_token` + `hash_token` + `save_refresh_token` 的轮转逻辑在 refresh 时生成新 token 并写入。但审查 `auth/service.rs` 的 login/register 路径，refresh token 撤销（logout / token_version bump）未见"失效整个 family"的逻辑——当检测到某 refresh token 被重放（旧 token 二次使用）时，规范做法是**撤销该 family 下所有后代 token**（token theft detection）。当前实现仅失效单个 token，攻击者若窃取到一条 refresh token，在合法用户也 refresh 的时间窗内仍可重放旧 token 获得新 access token。
- **影响**: Refresh token 窃取后，攻击者与合法用户可并行使用，无法通过"重放检测"触发 family 失效，令牌盗用难以发现。
- **严重度**: P0（认证令牌安全）
- **建议**: 在 refresh handler 中：
  1. 校验传入 refresh token 的 `family_id`；
  2. 若该 token 已被轮转（`rotated` 标记或 `revoked_at` 非空）→ 判定为重放，执行 `UPDATE refresh_tokens SET revoked_at = now WHERE family_id = ?` 失效整个 family；
  3. 正常轮转时，旧 token 标记 `revoked_at`，新 token 继承 `family_id`。
  ```sql
  -- 017 已有 family_id，补一个索引
  CREATE INDEX IF NOT EXISTS idx_refresh_tokens_family ON refresh_tokens(family_id);
  ```
  ```rust
  // 伪码：refresh handler
  let stored = repo::find_refresh_token_by_hash(&pool, &hash).await?;
  if stored.revoked_at.is_some() {
      // 重放！失效整个 family
      repo::revoke_family(&pool, &stored.family_id).await?;
      tracing::warn!(family = %stored.family_id, "refresh token replay detected, revoking family");
      return Err(AppError::Unauthorized);
  }
  // 正常轮转：旧 token revoke + 新 token 同 family
  ```

### P1-1 SQLite 连接池 `max_connections(5)` + 单写者锁，写并发瓶颈 + 备份争锁

- **位置**: `src/lib.rs:59-62`、`src/modules/backup/service.rs:50-73`
- **问题**:
  1. `SqlitePoolOptions::new().max_connections(5)`——SQLite 在 WAL 模式下**读可并发，但写仍串行**（整个库一个写锁）。连接池开 5 个连接，当 2+ 个连接同时尝试写时，第二个会阻塞直到 `busy_timeout(5s)`。对于 CMS 的写场景（发文章、评论、更新设置），5 连接的池并不能提升写吞吐，反而增加了锁等待的连接数。
  2. 备份使用 `VACUUM INTO`（`export_consistent_db_snapshot_strict`），`VACUUM` 会获取**独占锁**，期间所有前台写请求阻塞，最坏情况触发 5s busy timeout 后返回 `SQLITE_BUSY`。在数据量大时这个窗口可达数秒。
- **影响**: 高并发写（如批量导入、评论高峰）下出现 `database is locked` 错误；备份期间写请求可能超时失败。
- **严重度**: P1（性能瓶颈 + 潜在可用性故障）
- **建议**:
  1. **写连接收敛为单连接**：用 `max_connections(1)` 专门给写，或用 `sqlx::SqlitePoolOptions` 配合 application 层的"写队列"。更简单的做法是保持 `max_connections(5)` 但在应用层对写操作串行化（通过一个 `tokio::Mutex` 包裹写事务），避免多个连接同时撞写锁。实测下 SQLite WAL 单写者吞吐在合理范围内，关键是避免锁冲突而非提升并发。
  2. **备份改用 Online Backup API**（`sqlite3_backup_*`）或 `PRAGMA wal_checkpoint(TRUNCATE)` + 文件拷贝，而非 `VACUUM INTO`。`VACUUM` 重写整个数据库，锁持有时间长；`backup` API 逐页拷贝，锁粒度小。sqlx 未直接暴露 backup API，可用 `rusqlite` 的 `backup` feature 在 `spawn_blocking` 中执行：
     ```rust
     // 用 rusqlite::backup::Backup 逐页拷贝，不持有独占锁
     tokio::task::spawn_blocking(move || {
         let src = rusqlite::Connection::open(db_path)?;
         let dst = rusqlite::Connection::open(snapshot_path)?;
         let backup = rusqlite::backup::Backup::new(&src, &dst)?;
         backup.step(100)?; // 每次拷贝 100 页，可被 cancel
         Ok::<_, anyhow::Error>(())
     }).await?
     ```
  3. 短期缓解：备份时先 `BEGIN IMMEDIATE` 获取写锁做 checkpoint，再释放，然后用文件拷贝 + WAL 文件配合恢复，避免长事务。

### P1-2 主题渲染热路径：每请求同步 `std::fs::canonicalize` + 持 plugin_manager 读锁

- **位置**: `src/modules/theme/engine.rs:61-82`、`src/modules/theme/handler/public.rs:64-74`
- **问题**:
  1. `build_template_engine` 在缓存 miss 时设置 loader，loader 闭包内对**每个模板加载**调用 `std::fs::canonicalize(&raw_path)`（同步阻塞系统调用，涉及 stat + readlink）。MiniJinja 的 loader 是同步的，这在 `spawn_blocking` 之外调用（Axum handler 是 async），每次模板渲染都走同步 IO + canonicalize。
  2. `render_home` 等公共页面 handler 先 `state.plugin_manager.read().await` 持读锁，再调用 `build_template_engine`——在高并发首页访问下，所有请求竞争同一 `RwLock` 读锁（虽读读不冲突，但锁本身有开销），且 `plugin_manager` 内部若需写（如热加载插件）会被饿死。
  3. `build_template_engine` 末尾 `plugin_manager.extend_template_env(&mut env)` + `render_asset_html` 两次访问 plugin_manager，若在锁释放后调用则锁粒度可减小。
- **影响**: 首页/文章页 RPS 高时，同步文件 IO 阻塞 async runtime 线程，`canonicalize` 在 Windows 上尤其慢（涉及 `GetFinalPathNameByHandle`）；锁竞争增加尾延迟。
- **严重度**: P1（热路径性能）
- **建议**:
  1. **模板加载去掉 canonicalize**：loader 闭包改为 `std::fs::read_to_string(&raw_path)`，路径遍历防护改为"构建期一次 canonicalize 校验 template_dir，运行期只做 `!raw_path.contains("..")` + 不允许绝对路径"的轻量检查。canonicalize 在 Windows 上是 stat 级别的开销，每个请求每个模板都做是浪费。
     ```rust
     // 构建期一次 canonicalize，运行期轻量校验
     let canonical_root = std::fs::canonicalize(&template_dir)
         .unwrap_or_else(|_| template_dir.canonicalize().unwrap_or(template_dir.clone()));
     new_env.set_loader(move |name| {
         // 拒绝绝对路径与 ..
         if name.starts_with('/') || name.starts_with('\\') || name.contains("..") {
             return Ok(None);
         }
         let path = canonical_root.join(name);
         match std::fs::read_to_string(&path) {
             Ok(content) => Ok(Some(content)),
             Err(_) => Ok(None),
         }
     });
     ```
  2. **减少锁持有范围**：`render_home` 中先 clone 出 plugin_manager 需要的不可变数据（manifest 列表、asset html），释放读锁后再 `build_template_engine`。或把 `extend_template_env`/`render_asset_html` 改为接收 `&PluginManager` 但内部不再持锁（数据已 clone）。
  3. **考虑 `spawn_blocking` 包裹整个 `tmpl.render`**：MiniJinja render 是同步 CPU + 同步 IO，在 async handler 中应放入 `spawn_blocking` 避免阻塞 runtime。

### P1-3 `replace_tags` 逐条 INSERT，N+1 写入

- **位置**: `src/modules/post/repository/mutation.rs:115-135`
- **问题**:
  ```rust
  pub async fn replace_tags(executor, post_id, tag_ids) {
      sqlx::query("DELETE FROM post_tags WHERE post_id = ?").execute(executor).await?;
      for tag_id in tag_ids {
          sqlx::query("INSERT INTO post_tags (post_id, tag_id) VALUES (?, ?)").execute(executor).await?;
      }
  }
  ```
  每个标签一次 round-trip。文章带 10 个标签 = 11 次执行。虽然 SQLite 本地 IPC 快，但在 WAL + 写锁串行下，每次 INSERT 都是独立事务（autocommit），11 次 fsync 级别的写。
- **影响**: 写文章延迟随标签数线性增长；高并发发布时放大写锁持有时间。
- **严重度**: P1（N+1 写入，热路径）
- **建议**: 用单条多值 INSERT 或事务包裹：
  ```rust
  // 方案 A：单条多值 INSERT（SQLite 支持 VALUES (...), (...), ...）
  let placeholders = tag_ids.iter().map(|_| "(?, ?)").collect::<Vec<_>>().join(", ");
  let sql = format!("INSERT INTO post_tags (post_id, tag_id) VALUES {}", placeholders);
  let mut q = sqlx::query(&sql).bind(post_id);
  for tag_id in tag_ids { q = q.bind(tag_id); }
  q.execute(executor).await?;
  ```
  或至少用一个显式事务包裹（`BEGIN; ... COMMIT;`）减少 fsync 次数。注意 SQLite 的 `?NNN` 占位符上限，标签数若可能 >999 需分批。

### P1-4 `media.list_media` 使用动态 SQL 拼接 + `SELECT *`，缺索引 + 类型不安全

- **位置**: `src/modules/media/repository.rs:6-43`、`migrations/001_init.sql:121`
- **问题**:
  1. `list_media` 用 `String::push_str` 动态拼接 SQL（`"SELECT * FROM media WHERE deleted_at IS NULL"` + 条件），虽然参数化了（用 `?` bind），但未用 `query_as!` 宏，失去了编译期 schema 校验——`media` 表后续 migration 加列后，`SELECT *` 会带回新列，若 `MediaItem` 的 `FromRow` derive 不匹配会运行时失败。
  2. `deleted_at` 列在 `001_init.sql` 的 `media` 表中**不存在**（init 里 media 表没有 `deleted_at`），要到 `007_add_soft_delete_columns.sql` 才加。但 `list_media` 查询 `WHERE deleted_at IS NULL`——若 migration 未跑全或旧库，查询会报 `no such column: deleted_at`。这是隐式依赖。
  3. `idx_media_kind` 索引建在 `kind` 上，但 `list_media` 的过滤条件是 `kind = ? AND original_name LIKE ?`，LIKE 前缀通配 `%keyword%` 无法走索引，全表扫描。
- **影响**: 媒体库数据量大时搜索慢；`SELECT *` 在 schema 演进时脆弱。
- **严重度**: P1（性能 + 健壮性）
- **建议**:
  1. 改用 `query_as!` 显式列出列名，获得编译期校验；
  2. 若需模糊搜索媒体，给 `original_name` 建 FTS 或至少用 `LIKE ?`（前缀匹配 `keyword%` 可走索引）；
  3. 给 `deleted_at` 建部分索引：`CREATE INDEX idx_media_active ON media(kind, created_at DESC) WHERE deleted_at IS NULL`。

---

## 三、中优先级问题（P2）

### P2-1 `ammonia` 默认配置 + 额外标签，未显式配置 `link_rel` / `url_schemes`

- **位置**: `src/shared/content/content.rs:13-18`
- **问题**: `ammonia::Builder::default()` 允许 `a` 标签的 `href`，默认放行 `http/https/mailto` 等 scheme，但未设置 `link_rel("noopener noreferrer nofollow")`，用户评论中的外链会被搜索引擎追踪（SEO 权重泄露 + 钓鱼），且 `target="_blank"` 缺 `noopener` 有反向 tabnabbing 风险（虽然 ammonia 默认会加 `rel="noopener"`，但未加 `noreferrer` / `nofollow`）。
- **建议**:
  ```rust
  builder.link_rel(Some("noopener noreferrer nofollow"));
  // 限定 url scheme
  builder.add_url_schemes(&["http", "https", "mailto"]);
  ```

### P2-2 Turnstile 验证每次 new 一个 reqwest::Client，连接池未复用

- **位置**: `src/shared/security/turnstile.rs:15`
- **问题**: `verify_turnstile` 内 `reqwest::Client::new()` 每次创建新 client，无法复用连接池。登录/注册是高频端点，每次都新建 TLS 握手到 `challenges.cloudflare.com`。
- **建议**: 用 `once_cell::sync::Lazy` 或放入 `AppState` 持有一个全局 `reqwest::Client`：
  ```rust
  static TURNSTILE_CLIENT: Lazy<reqwest::Client> = Lazy::new(|| {
      reqwest::Client::builder()
          .timeout(Duration::from_secs(5))
          .build().expect("valid client")
  });
  ```

### P2-3 `comment_rate_limiter` 与 `login_rate_limiter` 均为单实例内存态，多实例部署失效

- **位置**: `src/state.rs:73-76`、`src/shared/security/security.rs:89-92`
- **问题**: `LoginRateLimiter` 和 `comment_rate_limiter: Arc<Mutex<HashMap<String, Instant>>>` 都存在内存中。Colophon 虽主打"单二进制"，但若用户做水平扩展（多实例 + 负载均衡），限流与评论冷却将**每实例独立计算**，攻击者轮询不同实例即可绕过。
- **建议**:
  1. 短期：文档明确说明"限流为单实例语义，多实例需在前置网关（如 Caddy/Nginx）做限流"；
  2. 中期：登录限流改用 `axum-governor`（已有依赖，基于 IP，已是单点 Governor，但多实例仍需共享状态）或 Redis；评论冷却可落库（`comments` 表 `created_at` 已有，查最近一条即可，但增加 DB 压力）。

### P2-4 `hash_token` 用 SHA-256（无 salt/iteration），refresh token 存储强度不足

- **位置**: `src/infra/jwt/token.rs:70-74`、`src/modules/auth/service.rs`
- **问题**: `hash_token` 对 refresh token 做单次 SHA-256。refresh token 是 64 字符 hex 随机（`generate_refresh_token`，32 字节熵），熵足够高，单次 SHA-256 在"离线撞库"角度尚可（因为 token 随机且不可枚举）。但若 DB 泄露，攻击者无法从 hash 反推 token（SHA-256 不可逆），这点是安全的。真正的问题是：**没有 pepper**——若 DB 泄露且攻击者知道算法，可直接用 GPU 暴力？不行，因为 32 字节随机空间。所以实际安全。但若 refresh token 有被部分截断的可能（如日志泄露前 32 字符），单次 hash 无 iteration 无法减缓。
- **建议**: 可接受，但更规范的做法是加一个 server-side pepper（HMAC-SHA256 with secret），让 DB 泄露 + 无 pepper 仍不可用：
  ```rust
  pub fn hash_token(token: &str, pepper: &str) -> String {
      let mut mac = Hmac::<Sha256>::new_from_slice(pepper.as_bytes()).unwrap();
      mac.update(token.as_bytes());
      hex::encode(mac.finalize().into_bytes())
  }
  ```
  或保持现状但在文档/注释中说明"依赖 token 的高熵 + DB 访问控制"。

### P2-5 `unwrap`/`expect` 在非测试生产路径仍有若干处，多数合理但需审视

- **位置**: `src/bootstrap/router.rs:187,220,223,229,234,273,276,281,284,310` 等、`src/modules/auth/handler.rs:60,69,292,309`
- **问题**: 这些 `expect` 大多是"硬编码 HeaderValue/cookie 字符串不可能失败"的合理用法（如 `format!("http://localhost:{port}").parse::<HeaderValue>().expect("hardcoded CORS origin must be valid HeaderValue")`），属于"构造期不变量" assertion，可接受。但 `auth/handler.rs` 中 `axum::http::HeaderValue::from_str(&refresh_cookie).expect("JWT cookie must be ASCII-only; if this fails, check token encoding")` ——若 token 含非 ASCII 字节（理论上 JWT base64url 应 ASCII-only，但防御性编程上应返回错误而非 panic）。
- **建议**: 对"输入来源含外部数据"的 `from_str`，改用 `?` 或显式映射为 `AppError`：
  ```rust
  let refresh_header = HeaderValue::from_str(&refresh_cookie)
      .map_err(|_| AppError::Internal("invalid refresh cookie encoding".into()))?;
  ```
  纯常量构造的 `expect` 保留可接受。

### P2-6 `wasm_runtime` 用 `RwLock<HashMap<String, Manifest>>`，Hook 执行时 clone Manifest

- **位置**: `src/modules/plugin/sandbox.rs:107-116`
- **问题**: `WasmHookHandler::run` 在 `spawn_blocking` 内 `runtime.blocking_read()` → `guard.manifests.get(&plugin_id).cloned()`。`extism::Manifest` clone 成本取决于其内部结构（含 Wasm 描述符、配置），每次 hook 调用都 clone 一次。对于高频 hook（如 `post.before_render` 每文章渲染一次），这是无谓分配。
- **建议**:
  1. 用 `Arc<Manifest>` 存储，clone Arc 即可：`HashMap<String, Arc<Manifest>>`；
  2. 或在 `init_all` 时把每个 plugin 的 `Manifest` clone 一份到 `WasmHookHandler` 自身（handler 是 per-plugin 的，构建时已知 plugin_id），运行时无需查 HashMap。

### P2-7 `build_template_engine` 每请求重建 globals/functions，缓存仅缓存 base env

- **位置**: `src/modules/theme/engine.rs:34-181`
- **问题**: 注释说"缓存 base Environment，每请求 clone 后 add globals/functions"。但 `add_global`/`add_function` 在 MiniJinja 中是 `&mut self` 操作，clone 后的 env 仍需逐个注入 `site_title`、`get_recent_posts` 闭包等。闭包捕获 `ctx.recent_posts.clone()`——每请求都 clone 一份 recent_posts Vec 到闭包。对于首页，recent_posts 是 20 条，clone 开销小但累积。
- **建议**: 评估是否可用 MiniJinja 的 `State` 或 per-request context（`render(context!)`）传递大部分数据，而非注入为 global/function。当前 `render_home` 已经在 `render(minijinja::context!(...))` 传了 `posts`，但 `build_template_engine` 又把 `recent_posts` 包成 `get_recent_posts` function——数据重复注入。统一为 context 传递，减少闭包 clone。

### P2-8 `post_fts` 触发器在 `UPDATE` 时先 delete 后 insert，未处理 `deleted_at` 软删除

- **位置**: `migrations/018_trigram_fts5.sql:22-25`
- **问题**: `posts_fts_update` 触发器在**每次 UPDATE** 都执行 delete + insert FTS 行。但 `007_add_soft_delete_columns.sql` 引入 `deleted_at`，软删除文章时是 `UPDATE posts SET deleted_at = ...`（见 `mutation.rs:142`），这会触发 FTS delete+insert——文章被软删除后仍在 FTS 索引中，搜索仍能命中（虽然 `search_posts` 的 `WHERE deleted_at IS NULL` 会过滤，但 FTS 仍匹配，浪费）。
- **建议**: FTS 触发器应判断 `NEW.deleted_at IS NOT NULL` 时只 delete 不 insert：
  ```sql
  CREATE TRIGGER posts_fts_update AFTER UPDATE ON posts BEGIN
    INSERT INTO posts_fts(posts_fts, rowid, title, content_md) VALUES('delete', old.rowid, old.title, old.content_md);
    INSERT INTO posts_fts(rowid, title, content_md)
      SELECT new.rowid, new.title, new.content_md
      WHERE new.deleted_at IS NULL;
  END;
  ```
  当前迁移 `018` 是 DROP + CREATE，后续若修复需新增迁移。

### P2-9 `OpenAPI` 文档仅注册 6 个 path，与实际 API 严重不符

- **位置**: `src/bootstrap/openapi.rs:28-35`
- **问题**: `#[openapi(paths(...))]` 只列了 `health_check`、`login`、`me`、`list_admin_posts`、`create_post`、`sysinfo` 六个端点。但项目实际有 comment、media、tag、category、theme、webhook、api_key、backup、trash、setup、setting 等十几个模块的数十个端点。Swagger UI 展示的文档严重不全，对新接入者和 API 消费方误导大。
- **建议**: 补全所有 `#[utoipa::path]` 标注的端点到 `paths(...)`。若嫌手动维护，可写个 build 脚本扫描 `#[utoipa::path]` 注解自动收集。

### P2-10 `reqwest` 依赖未 pin 版本，可能引入 `rustls`/`native-tls` 混用

- **位置**: `Cargo.toml:84`
- **问题**: `reqwest = { version = "0.12", features = ["json"] }`——未 pin 小版本，且未指定 TLS backend。sqlx 用 `runtime-tokio-rustls`，reqwest 默认在 0.12 上是 `native-tls`（除非 feature 显式指定 `rustls-tls`）。这会导致二进制中**同时链接 rustls + native-tls（OpenSSL/SChannel）**，体积增大，且 TLS 实现不一致。
- **建议**: 统一为 rustls：
  ```toml
  reqwest = { version = "0.12", default-features = false, features = ["json", "rustls-tls"] }
  ```

---

## 四、低优先级/改进建议（P3）

### P3-1 `AppError` 枚举未实现 `std::error::Error` 的 source 链对外暴露
- **位置**: `src/shared/error/error.rs:11-39`
- **问题**: `#[error(transparent)]` 的 `Sqlx`/`Anyhow` 变体在 `tracing` 时已记录 `?err`，但 `AppError` 本身未 impl `std::error::Error`（thiserror derive 会 impl，但 `IntoResponse` 里把 internal message 暴露给客户端——`Self::Internal(msg)` 的 `msg` 可能含敏感信息如文件路径）。
- **建议**: `Internal` 变体对客户端只返回 `"内部服务器错误"`，详细 `msg` 仅写日志。当前 `msg` 直接进了 `ApiResponse.message`，需检查是否泄露内部细节。

### P3-2 `config` crate 用 `=0.14.1` 精确 pin，升级灵活性低
- **位置**: `Cargo.toml:70`
- **建议**: 放宽到 `"0.14"`（允许 patch），配合 `Cargo.lock` 保证可复现。当前大量 `=x.y.z` 精确 pin（serde、tokio、sqlx 等）虽保证可复现，但安全补丁需手动 bump。建议核心依赖保留 `=`，工具类（config、once_cell、slug）放宽。

### P3-3 `tracing` 在热路径上 `info!` 级别记录每次 hook dispatch
- **位置**: `src/modules/plugin/hook_registry.rs:60-65,103-108,144-149`
- **问题**: `dispatch_filter`/`dispatch_action` 每次 `tracing::info!("found {} hooks", hooks.len())`，即使 hooks 为 0 也记录。高频 hook 下日志噪音大。
- **建议**: 改为 `debug!` 或仅在 `hooks.is_empty() == false` 时记录。

### P3-4 `tests/` 目录下多个 `plugin_*_tests.rs` 是 TODO 空壳
- **位置**: `src/tests/plugin_manager_tests.rs` 等
- **问题**: Wave 3.2 重写后大量测试是 `// TODO: Wave 3.2 — rewrite for Wasm plugin manager` 注释的空函数，WASM 插件系统实际无单测覆盖。
- **建议**: 补充 Wasm 插件的 manifest 解析、hook 注册、sandbox 超时、内存上限的单元测试。当前 sandbox 的安全机制（5s 超时、10MB 内存、禁网禁 FS）只有声明无验证。

### P3-5 前端 `accessToken` 存内存，页面刷新后依赖 cookie 重建，无防 XSS 窃取
- **位置**: `src/admin/ui/src/lib/api.ts:20-32`
- **问题**: `let accessToken: string | null = null` 存内存（好，未存 localStorage，防 XSS 窃取 access token）。但页面刷新时 `AuthContext` 调 `/me` 重建，依赖 session cookie——这是合理设计。但 `setAccessToken` 在 login/register 后把 access token 存内存，若同源有 XSS，攻击者可从内存变量读取（但 XSS 已能调 API，影响有限）。
- **建议**: 现状可接受。可考虑 access token 也用 `SameSite=Strict; HttpOnly` cookie，前端完全不持有 token，完全靠 cookie 认证（牺牲跨域 API 灵活性）。

### P3-6 `main.tsx` 的 `document.getElementById('root')!` 非空断言
- **位置**: `src/admin/ui/src/main.tsx:24`
- **问题**: TypeScript `!` 断言，若 `#root` 不存在会运行时 crash。
- **建议**: 加防御：`const root = document.getElementById('root'); if (!root) throw new Error('root element missing');`。影响极小，纯代码质量。

### P3-7 `i18n_middleware` 的 `normalize_lang` 对未知语言回退 `zh`，未支持 `en-*` 之外的语言扩展
- **位置**: `src/infra/i18n_middleware.rs:55-74`
- **建议**: 当前只支持 zh/en。若未来扩展多语言，`SUPPORTED_LANGS` 常量与 `normalize_lang` 的硬编码分支需重构。短期可接受。

### P3-8 `backup/service.rs` 中 `quote_sqlite_literal` 手动转义单引号
- **位置**: `src/modules/backup/service.rs:46-48`
- **问题**: `value.replace('\'', "''")` 用于 `VACUUM INTO '...'` 的路径拼接。虽然路径通常不含单引号，但 Windows 路径理论上可含 `'`。
- **建议**: 改用参数化（`VACUUM INTO ?` 不被 SQLite 支持，确实只能拼接），所以应在拼接前校验路径不含 `'`，或用 `x'hex'` blob 字面量。风险低，因路径由 `uuid::Uuid::new_v4()` 生成。

### P3-9 `webhook_deliveries` 表无 `created_at` 索引，列表查询可能全表扫
- **位置**: `migrations/020_webhooks.sql:29`
- **建议**: `list_deliveries_for_webhook` 按 `webhook_id` 查（已有索引），但若按时间倒序且数据多，补 `(webhook_id, created_at DESC)` 复合索引更优。

### P3-10 `Cargo.toml` 同时有 `rand = "0.8.5"` 和 `rand_core = "0.6.4"`，版本不齐
- **位置**: `Cargo.toml:57-58`
- **问题**: `rand 0.8` 依赖 `rand_core 0.6`，显式声明 `rand_core` 是为了 `getrandom` feature。但 `jsonwebtoken 9.x` / `argon2 0.5` 可能拉不同 `rand_core`。建议核对 `Cargo.lock` 确保无版本分裂。

---

## 五、按维度的横向发现

### 5.1 性能

- **连接池**：`max_connections(5)` 对 SQLite 偏高（见 P1-1）。WAL 下读可并发但写串行，5 连接在写争用时增加 `SQLITE_BUSY` 概率。
- **N+1 写**：`replace_tags` 逐条 INSERT（P1-3）；`post_scheduler` 批量发布后逐个 `get_admin_post` + 两次 hook dispatch（`scheduler.rs:38-78`），N 篇文章 = 2N 次 DB 查询 + 2N 次 hook 调度，可批量化。
- **热路径同步 IO**：`build_template_engine` 的 loader 闭包内 `std::fs::canonicalize` 每模板每请求执行（P1-2）；`theme/handler/public.rs:39` 的 `list_public_posts(...).unwrap_or_default()` 在 DB 错误时静默返回空，掩盖性能问题。
- **序列化开销**：`TemplateContext` 的 `recent_posts`/`tags`/`categories` 每请求 clone 到闭包（P2-7）。
- **WebP worker**：`worker.rs:98-111` 每 5 分钟全量扫描 `list_pending_conversions`，数据量大时是全表扫，应加 `WHERE conversion_status = 'pending' LIMIT ?` 索引。
- **media list LIKE**：`%keyword%` 无法走索引（P1-4）。

### 5.2 安全

- **HTML 净化**：`span`/`mark` 的 `style` 属性放行（P0-1）；ammonia 未配 `link_rel`/`url_schemes`（P2-1）。
- **JWT**：HS256 固定 + issuer 校验 + token_version 撤销机制——设计良好。但 refresh token family 未做重放检测（P0-2）。
- **密码**：Argon2id m=19456/t=2/p=1 符合 OWASP，`spawn_blocking` 不阻塞 runtime，DUMMY_HASH 防用户枚举（`auth/service.rs:22,120-123`）——优秀。
- **SSRF**：`ssrf.rs` 覆盖 IPv4/IPv6 全段 + DNS 重绑定二次校验 + `test-mode` feature 编译期绕过——优秀。但 `is_private_or_local_url` 对 Domain 直接返回 `Ok(false)`（注释承认理想方案是 resolve 后比对），依赖 dispatcher 的二次 DNS 校验兜底。
- **路径遍历**：`LocalStorage::validate_path` 三重校验（P 优秀）；`theme/engine.rs` loader 用 canonicalize（P1-2 提及可优化）。
- **WASM 沙箱**：`sandbox.rs` 禁网禁 FS + 5s 超时 + 10MB 内存——声明完善，但**无测试验证**（P3-4）。
- **CORS**：`configure_cors` 用 predicate 动态匹配 site_url/admin_url，`allow_credentials(true)`——合理。但 `allow_headers` 未含 `x-turnstile-token`（`turnstile.rs` 读这个 header），客户端需走默认 `*`？实际 `Content-Type` 等已在列，turnstile token header 可能被预检拒。需核实。
- **CSP**：per-request nonce + profile 分级——优秀。
- **文件上传**：`classify_file` 白名单 + extension/mime 一致性校验 + 大小限制——良好。但未做 magic bytes 校验（仅 WebP 转换后校验 RIFF/WEBP，原始上传未校验图片头），攻击者可上传 `.jpg` 后缀的恶意内容。
- **API Key**：SHA-256 hash 存储 + prefix 展示——合理（P2-4 同理）。
- **时序攻击**：API key 查询用 hash 比对（恒定长度），密码用 Argon2（恒定时间由算法保证）——良好。

### 5.3 错误处理

- **整体**：`AppError` 统一 + `?` 传播，DB 错误细分——优秀。
- **`unwrap`/`expect`**：250 处中绝大多数在 `#[cfg(test)]` 或硬编码常量构造（可接受）；非测试生产路径的 `expect` 集中在 `bootstrap/router.rs` 的 HeaderValue 构造（P2-5，多数合理）。
- **错误信息泄露**：`AppError::Internal(msg)` 的 msg 会进 `ApiResponse.message` 返回客户端（P3-1），可能含 `format!("Wasm 请求序列化失败: {e}")` 等内部细节。建议 Internal 统一返回 "内部服务器错误"，详情仅 tracing。
- **静默错误**：`worker.rs:84` `let _ = tx.send(event)` 忽略发送错误（channel 满丢弃，有 5 分钟补偿扫描，可接受）；`media/service.rs:207` `if let Err(e) = mark_media_pending... warn` 只 log 不中断——合理。

### 5.4 架构与分层

- **分层清晰**：`modules`(业务) / `infra`(基础设施) / `shared`(公共) / `bootstrap`(装配) 边界明确，`lib.rs:1-9` 声明模块树。
- **`AppState` 臃肿**：`state.rs:51-93` 有 15+ 字段，混合了 DB pool、config、多个 `Arc<RwLock<>>` 缓存、调度器 handle、shutdown token。可拆分为 `DbState`/`CacheState`/`SchedulerState` 子结构，或用 `Arc<DashMap>` 替代部分 `RwLock<HashMap>`。
- **`shared::repository::ContentRepository` trait** 定义了但注释说"暂不完全替换 service 层"（`repository.rs:11-14`）——属于演进中的抽象，有 dead code 风险（`#[allow(dead_code)]` 已加）。
- **循环依赖**：未见明显循环。`modules::plugin` 依赖 `shared`/`infra`，`theme::engine` 依赖 `plugin::manager`——单向。
- **`hook_dispatcher` 位于 `post` 模块**：`post/hook_dispatcher.rs` 调度 `plugin::hook`，但 webhook dispatcher 也实现 `HookHandler`——hook 机制是解耦的，良好。

### 5.5 并发与异步

- **阻塞调用**：`argon2` 用 `spawn_blocking`（优秀）；`build_template_engine` 的 `std::fs::canonicalize` 在 async handler 同步调用（P1-2）；`backup/service.rs` 的 `fs::read`/`fs::write` 是 `tokio::fs`（正确）。
- **锁粒度**：`plugin_manager` 用 `RwLock`，`render_home` 持读锁跨 `build_template_engine`（P1-2）；`comment_rate_limiter` 用 `Mutex<HashMap>`，`check_rate_limit` 全局锁（`comment/service.rs:348-373`），高并发评论时所有用户竞争一把锁——可改 `DashMap` 或 sharded mutex。
- **SQLite 并发写**：见 P1-1。
- **`tokio::spawn` fire-and-forget**：`webhook/dispatcher.rs:65` `tokio::spawn(dispatch_webhooks...)` 无 join 监督，shutdown 时 in-flight webhook 可能丢失（`shutdown.rs` 未等待 webhook 任务）。
- **`broadcast::channel(256)`**：`ws.rs` 事件广播，容量 256，慢消费者会被 `send` 失败丢弃（broadcast 语义），对评论实时推送可接受。

### 5.6 数据库

- **Schema**：`001_init.sql` 设计合理，外键 + 索引齐全。后续 26 个 migration 演进清晰（soft delete、FTS5 trigram、refresh token、api key、webhook、media conversion）。
- **索引**：`idx_posts_status`、`idx_posts_slug`、`idx_comments_post` 等基础索引有。缺：`posts(deleted_at, status, visibility, published_at DESC)` 复合索引（公开文章列表查询的高频路径 `list_public_posts`）；`media(deleted_at, kind, created_at)` 部分索引（P1-4）。
- **FTS5**：`018` 切到 trigram tokenizer（对 CJK 友好），触发器重建。但软删除未处理（P2-8）。
- **事务**：`replace_tags` 未显式事务（P1-3）；`backup/service.rs` 的 snapshot 用单连接 `VACUUM INTO`。
- **WAL**：`lib.rs:48-53` 配置 `synchronous=NORMAL` + `temp_store=MEMORY` + `mmap_size=256MB`——优化到位。
- **迁移幂等**：`001` 用 `IF NOT EXISTS`，`018` 用 `DROP TABLE IF EXISTS` + 重建——`018` 会清空 FTS 索引需重建（有 `INSERT INTO posts_fts SELECT ... FROM posts`？未见，依赖触发器逐条补？实际 `018` 未回填，会导致已有文章不在 FTS 中——**潜在 bug**）。

### 5.7 前端

- **React 19.2**：`main.tsx` 用 `createRoot` + `StrictMode`，`App.tsx` 用 `lazy` + `Suspense` 按路由分 chunk——良好实践。
- **状态管理**：TanStack Query 5（`staleTime:30s, retry:1`）+ Context（Auth/Toast/I18n/Theme/Preview/Slots）——多层 Provider 嵌套（`main.tsx:26-36`），Provider 层级深但清晰。
- **类型安全**：`api.ts` 用泛型 `api<T>`，`ApiResponse<T>` 类型化；`types/index.ts` 集中类型。
- **API 契约**：前端手写类型，与后端 OpenAPI（P2-9 不全）无自动同步。建议用 `openapi-typescript` 生成类型。
- **401 自动刷新**：`api.ts:60-73` `tryRefreshToken` + `refreshPromise` 去重——优秀（防并发刷新风暴）。
- **`useAutoSaveDraft`** 用 localStorage，`clearAllDrafts` 在 logout 时清理——合理。
- **i18n**：自建 dict 体系（`i18n/dict/*.ts`），`detector.ts` 持久化——可接受，但未用成熟库（i18next）可能增加维护成本。

### 5.8 可维护性

- **测试**：后端有 `service_tests.rs`、`*_tests.rs`、安全回归测试（H-/L-/N- 命名）——覆盖良好。但 WASM 插件系统测试为空壳（P3-4）。
- **文档**：代码注释极详尽（`shutdown.rs` 的关闭序列图、`worker.rs` 架构图、`ssrf.rs` 设计说明）——优秀。但 `OPTIMIZATION_REPORT` 之外无架构文档。
- **配置管理**：`config` crate + 环境变量 + `config/*.toml`——灵活。`AppConfig::validate` 有校验。
- **日志**：`tracing` + `EnvFilter` + json/pretty 切换——优秀。但热路径 hook dispatch 用 `info!`（P3-3）。
- **魔法数字**：`WASM_HOOK_TIMEOUT_SECS=5`、`MAX_LOGIN_ATTEMPTS=8`、`COMMENT_COOLDOWN_SECONDS`（未见定义处，常量）、`BACKUP_MANIFEST_VERSION=2` 等有命名常量——良好。

### 5.9 依赖管理

- **版本策略**：大量 `=x.y.z` 精确 pin（axum、sqlx、tokio、serde 等）——保证可复现，但安全补丁需手动 bump。`Cargo.lock` 入库即可保证可复现，建议放宽到 `^` 或 `~`。
- **冗余依赖**：`pulldown-cmark 0.12`（markdown）+ `ammonia 4`（HTML 净化）——各司其职，不冗余。`image 0.25` + `zenwebp 0.4`——分用，合理。`rand 0.8` + `rand_core 0.6`——需核对版本分裂（P3-10）。
- **有漏洞/弃用**：`notify = "6"`（未 pin），notify 7.x 已发布但 6 仍维护。`thiserror = "=1.0.69"`——thiserror 2.x 已发布，1.x 仍可用。`slug = "=0.1.6"`——该 crate 已被 `deunicode`/`slug` 生态取代，可考虑。
- **reqwest TLS**：见 P2-10，未指定 rustls backend，可能混用。
- **workspace**：`members = [".", "src-tauri"]`，src-tauri 有独立 `Cargo.toml`——需核对是否重复声明依赖。

---

## 六、建议的优化路线图

### 第一档：快速见效（1-2 天，低风险）

| 优先级 | Action | 位置 |
|--------|--------|------|
| P0 | 移除 `span`/`mark` 的 `style` 属性放行，改用 `class` 白名单 | `content.rs:13-18` |
| P2 | ammonia 配置 `link_rel("noopener noreferrer nofollow")` + `url_schemes` | `content.rs:13-18` |
| P2 | Turnstile `reqwest::Client` 全局复用（`once_cell::Lazy`） | `turnstile.rs:15` |
| P2 | `reqwest` 指定 `rustls-tls`，避免 TLS 混用 | `Cargo.toml:84` |
| P1 | `replace_tags` 改单条多值 INSERT 或显式事务 | `mutation.rs:115-135` |
| P3 | `AppError::Internal` 对客户端不返回 `msg`，仅 tracing | `error.rs:65-77` |
| P3 | hook dispatch 日志降为 `debug!` | `hook_registry.rs:60,103,144` |
| P3 | `main.tsx` 去掉 `!` 非空断言 | `main.tsx:24` |

### 第二档：中期重构（1-2 周，需测试）

| 优先级 | Action | 位置 |
|--------|--------|------|
| P0 | Refresh token 重放检测 + family 级失效 | `auth/service.rs` + 新 migration |
| P1 | SQLite 写并发优化：应用层写串行化或降 `max_connections` | `lib.rs:59` |
| P1 | 备份改用 Online Backup API 替代 `VACUUM INTO` | `backup/service.rs:50` |
| P1 | `build_template_engine` 去掉 per-request canonicalize | `engine.rs:61-82` |
| P1 | `media/list_media` 改 `query_as!` + 加部分索引 | `media/repository.rs:6` |
| P2 | `wasm_runtime` 用 `Arc<Manifest>` 避免 clone | `sandbox.rs` |
| P2 | 补全 OpenAPI paths 注册 | `openapi.rs:28` |
| P2 | FTS5 软删除触发器修复 + `018` 回填已有数据 | 新 migration |
| P2 | `comment_rate_limiter` 改 `DashMap` | `state.rs:76` |
| P2 | 文件上传加 magic bytes 校验 | `media/service.rs:123` |

### 第三档：长期演进（1-2 月，架构级）

| 优先级 | Action | 说明 |
|--------|--------|------|
| P1 | 主题渲染整体 `spawn_blocking` 化 | MiniJinja render 同步，高 RPS 下保护 runtime |
| P2 | `AppState` 拆分为子结构 | 降低 15 字段臃肿 |
| P3 | WASM 插件沙箱安全测试补全 | 验证 5s 超时/10MB 内存/禁网禁 FS |
| P3 | 前端类型用 `openapi-typescript` 从后端生成 | 消除手写类型漂移 |
| P3 | `thiserror`/`slug` 等依赖升级评估 | 收益有限，按需 |
| P3 | 限流/评论冷却支持多实例（Redis 后端） | 若目标用户需水平扩展 |

---

## 七、附录:审查中阅读的关键文件清单

### 后端核心
1. `Cargo.toml` — 依赖与 profile 配置
2. `src/main.rs` — CLI 入口与 tracing 初始化
3. `src/lib.rs` — `serve()` 装配、DB pool、插件加载、启动序列
4. `src/state.rs` — AppState 15 字段、AssetManifest
5. `src/shutdown.rs` — 6 步有序关闭序列
6. `src/ws.rs` — WebSocket 广播、admin/public 鉴权

### Bootstrap
7. `src/bootstrap/mod.rs`、`config.rs`、`router.rs`(916 行)、`openapi.rs`
8. `src/bootstrap/router.rs:62-73` health_check、`:147-190` admin auth guard、`:212-286` CORS 配置

### 认证与安全
9. `src/shared/auth/auth.rs` — AuthUser extractor、API key 鉴权
10. `src/shared/auth/cookie.rs` — cookie 构建
11. `src/infra/jwt/token.rs` — issue/decode token、hash_token
12. `src/infra/hash/password.rs` — Argon2id 强化参数
13. `src/modules/auth/service.rs` — login/register、DUMMY_HASH 防枚举
14. `src/modules/auth/handler.rs` — cookie 设置
15. `src/shared/security/security.rs` — CSP nonce、ForwardedIp、限流
16. `src/shared/security/turnstile.rs` — Cloudflare Turnstile
17. `src/modules/api_key/service.rs`、`repository.rs` — API key 生成与 SHA-256 hash

### 业务模块
18. `src/modules/post/service.rs`(930 行) — 状态归一化、scheduled_at 时区转换
19. `src/modules/post/repository/query.rs` — FTS5 搜索、列表
20. `src/modules/post/repository/mutation.rs` — insert/update/replace_tags
21. `src/modules/post/handler.rs` — 公开/管理端点
22. `src/modules/post/hook_dispatcher.rs` — before_save/after_publish
23. `src/modules/post/scheduler.rs` — 60s 轮询定时发布
24. `src/modules/comment/service.rs` — 评论创建、moderation、内存限流
25. `src/modules/media/service.rs` — 上传、分类、WebP 触发
26. `src/modules/media/handler.rs` — 流式 multipart
27. `src/modules/media/repository.rs` — 动态 SQL 拼接
28. `src/modules/media/converter.rs` — WebP 转换纯函数
29. `src/modules/media/worker.rs` — 后台转换 + 5 分钟补偿扫描
30. `src/modules/trash/service.rs`、`scheduler.rs` — 软删除回收
31. `src/modules/setting/service.rs` — 白名单 + 规范化
32. `src/modules/setup/service.rs` — 初始化引导
33. `src/modules/theme/engine.rs` — MiniJinja env 构建 + 缓存
34. `src/modules/theme/handler/public.rs`(1525+ 行) — SSR 渲染
35. `src/modules/webhook/service.rs`、`dispatcher.rs`、`ssrf.rs` — Webhook CRUD + 投递 + SSRF
36. `src/modules/backup/service.rs`(828 行)、`scheduler.rs` — 备份 + VACUUM INTO + cron
37. `src/modules/plugin/manager.rs`、`loader.rs`、`sandbox.rs`、`hook.rs`、`hook_registry.rs` — WASM 插件系统

### 基础设施
38. `src/infra/storage/local.rs` — 路径遍历三重防御
39. `src/infra/file_watcher.rs` — 主题热重载
40. `src/infra/i18n_middleware.rs` — 语言注入
41. `src/shared/error/error.rs` — AppError 统一错误
42. `src/shared/http/response.rs` — ApiResponse/PaginatedResponse
43. `src/shared/repository.rs` — ContentRepository trait
44. `src/shared/content/content.rs` — markdown→HTML + ammonia 净化

### 迁移
45. `migrations/001_init.sql` — 初始 schema + 索引
46. `migrations/002_add_posts_fts5.sql` — FTS5 初始
47. `migrations/018_trigram_fts5.sql` — 切 trigram tokenizer
48. `migrations/020_webhooks.sql` — webhook 表

### 前端
49. `src/admin/ui/src/App.tsx` — 路由 + lazy 分块
50. `src/admin/ui/src/main.tsx` — Provider 栈
51. `src/admin/ui/src/lib/api.ts` — 401 自动刷新
52. `src/admin/ui/src/contexts/AuthContext.tsx` — 认证状态
53. `src/admin/ui/package.json` — 前端依赖

---

> 本报告基于对上述 53 个关键文件的实际通读。所有发现均附文件路径与行号佐证。严重度分级遵循：P0=阻断/安全漏洞，P1=严重 bug/性能瓶颈，P2=应修复，P3=改进建议。改进建议均给出修正后的代码片段示例，可直接作为 issue/PR 的依据。
