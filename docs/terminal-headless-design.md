# Phase 8 · 远程 CLI、Headless 和 MCP 设计

本文记录设计目标。当前远程 CLI 与 stdio MCP 的用法及边界见[终端写作指南](remote.md)。凭据通过环境变量引用，暂未接入系统凭据库或密钥文件。

## 1. 启动边界与凭据

入口首先解析命令。无参数启动保留现有行为，服务端路径才加载站点配置和后台任务。本地导出与迁移只初始化各自需要的依赖。远程 CLI 和 stdio MCP 共享异步 REST 客户端，不初始化 AppState、数据库、Wasm、媒体目录、调度器或监听端口。MCP HTTP 后续单独启用。诊断走 stderr，stdout 只传数据或 MCP 帧。

- profile 只记录非敏感站点信息及密钥引用。优先系统凭据库，显式选择文件回退时在用户配置目录原子创建，Unix 从创建时即为 0600，Windows 限当前用户 ACL。无法保证权限时拒绝落盘。
- 显式站点参数优先于 COLOPHON_URL，其次是选中 profile。COLOPHON_API_KEY 优先于 profile 凭据。环境变量不自动写回。变更源站时不得携带其他站点保存的密钥，不向跨源重定向转发凭据。密钥只从安全提示、凭据库或环境获取。
- 非交互调用支持 --json、--stdin。退出码建议为 0 成功、2 输入无效、3 身份或权限错误、4 未找到、5 版本冲突、6 网络错误、7 服务端错误。错误包含稳定代码及请求 ID，日志不含凭据。
- 验收需在空目录运行远程命令和 MCP，覆盖成功、断网、认证失败。除显式同步操作外，目录应保持为空。

## 2. 权限与预览

服务端按身份、密钥 scope、资源和动作逐项检查。现有 read_only 与 read_write 映射到角色，迁移需明确旧密钥行为，禁止静默提权。授予权限不能超出签发者权限，撤销后所有客户端都失效。

| 动作 | 必需授权 | 限制 |
|---|---|---|
| 读取草稿与签发预览 | posts:drafts 与对应资源访问权 | 预览另需 posts:preview |
| 新建、更新草稿 | posts:write | 禁止通过状态字段、更新已发布正文或定时任务绕过发布授权 |
| 发布、撤回 | posts:publish | 同时修改正文另需 posts:write |
| 删除 | posts:delete | 不含永久清空与恢复 |
| 媒体与分类 | media:read、media:write、taxonomy:write 按动作检查 | 不授权全站管理 |
| 备份 | backup:create 与 backup:restore 分离 | 不默认提供给 Agent |

预览凭据绑定站点、单一 post_id、版本、用途和到期时间，默认 10 分钟，撤销、过期、跨文章、跨版本均拒绝。优先使用短时随机凭据，服务端只保留摘要。不得将凭据写到访问日志或分析系统。预览成功与错误响应，以及外部 Astro 或 Next.js 预览页面均设置以下响应头。

```http
Cache-Control: no-store
X-Robots-Tag: noindex
Referrer-Policy: no-referrer
```

公开列表保留 PublicPostSummary。fields 使用允许列表，未知字段报错。ETag 以最终公开表示生成，包含字段组合、语言、分页与过滤结果。先鉴权再判断 If-None-Match，仅满足条件时返回 304。预览和私有响应不复用公开缓存。

## 3. Markdown 与媒体

1. post push 解析 Frontmatter 与 Markdown 语法树，识别封面和相对图片，包括引用式图片。保留代码块、远程 URL 和原始文件。默认拒绝越出工作目录的符号链接或路径。--stdin 使用相对路径时显式指定基准目录。
2. 客户端计算原始字节 SHA-256，服务端在任何 WebP 转换前流式独立计算并验证 source_sha256。最终文件摘要单独保存。历史记录缺原图时保留空值，不把 WebP 摘要冒充原图摘要。
3. 去重查询只在当前站点、授权可读媒体和相同转换策略范围内进行。命中后复用可用资源的最终 URL。转换中返回任务状态，失败可重试。并发上传通过数据库约束及幂等键收敛，不能泄漏无权访问的媒体。
4. 只在提交副本中替换 URL。首次成功后再保存同步状态。重复推送同一 PNG 只创建一个最终资源，修改图片但不改正文也应触发同步。

## 4. 同步与冲突

工作区根目录使用 .colophon-sync.json，默认忽略版本控制，不含凭据、正文及预览链接。按站点稳定 ID 和规范化相对路径分区。示例数据如下。

```json
{"version":1,"sites":{"site-a":{"notes/a.md":{"post_id":"p1","remote_revision":12,"last_synced_hash":"sha256:…"}}}}
```

- 以 post_id 更新，slug 可变。哈希覆盖正文、Frontmatter 和引用资源摘要。文件改名提供显式重新绑定，匹配有歧义时提示，不按 slug 静默覆盖或重复创建。
- push 默认只写草稿。pull 默认拒绝覆盖已修改文件。sync 先展示计划，远端删除不自动传播。除明确 pull 目标外不写用户 Markdown。并发写入使用工作区锁和同目录原子替换。
- 每次内容修改都推进服务端单调版本号，独立于历史清理。更新在事务中比较期望版本，冲突返回 409 或 412，保留本地文件及上次同步状态。支持 diff 后显式解决。首次创建使用幂等键，网络中断重试不得重复发文。
- 验收覆盖改 slug、跨站同路径、双端同时修改、附件独立变更、远端删除、上传中断、状态写入失败与只读目录。

## 5. MCP 工具边界

首先提供 stdio。默认候选工具为 list_posts、get_post、upsert_draft、upload_media、list_media、list_taxonomies、get_preview_url、diff_post。工具清单与实际调用都取服务端权限和本地策略交集。默认最多 8 个，缺少权限继续裁剪。

publish_post 必须同时指定 --allow-publish 并具备 posts:publish，delete_post 同理需要 --allow-delete 与 posts:delete。默认禁用两者。不提供通用 REST 代理、任意文件读取、备份恢复或密钥管理工具。工具参数使用结构化输入，文件上传限制在显式允许的工作区。即使客户端直接调用隐藏工具也必须拒绝。

## 6. 交付顺序

先验证授权矩阵和版本条件写入，再实现预览、公开 API、远程客户端、Markdown 与媒体同步，最后接入 MCP。自定义字段待真实用户反馈后确定，不作为首个候选版的前置条件。
