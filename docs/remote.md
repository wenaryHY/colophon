# Colophon 远程写作

服务端和终端请使用相同版本的 Colophon。客户端只使用 REST，不读取站点 TOML，不创建本地数据库。

本版本仅接受以 `col_` 开头、后接 64 位十六进制字符的 API 密钥。升级后请在后台重新签发密钥，并更新 CLI、MCP 和 CI 使用的环境变量。直接修改旧密钥的前缀无效。

在后台的 API 密钥页面选择自定义权限。常用组合如下。

| 用途 | 权限 |
| --- | --- |
| 读取文章和草稿 | `posts:drafts` |
| 编辑 Markdown 草稿 | 再加 `posts:write` |
| 创建预览链接 | 再加 `posts:preview` |
| 上传、复用插图或封面 | 再加 `media:read,media:write` |
| 发布或撤回 | 在读取权限上加 `posts:publish` |
| 移到回收站 | `posts:delete` |
| 分类及标签维护 | `taxonomy:write` |
| 备份或恢复 | 分别为 `backup:create` 和 `backup:restore` |

旧 `read_only` 保留成员级读取权限，无法查看管理端草稿。管理员签发的旧 `read_write` 具有完整管理权限。请为不同客户端签发独立密钥，尤其不要将有恢复权限的密钥交给自动化程序。

## 连接站点

将密钥通过密钥管理器或 CI 注入环境变量 `COLOPHON_API_KEY`。站点地址使用 `--url`、`COLOPHON_URL` 或已保存的 profile，按此顺序查找。除本机回环地址外须使用 HTTPS。禁止跟随重定向。

```sh
colophon login --url https://blog.example.org
colophon post list --page 1 --json  # 只列摘要和标签
colophon post get POST_ID --json     # 获取正文
colophon login --profile work --url https://work.example.org --key-env COLOPHON_WORK_KEY
colophon post list --profile work --json
```

login 只将站点和变量名写入用户配置目录。密钥值不落盘，每次调用都需能读取相应变量。全局变量 `COLOPHON_API_KEY` 优先于 profile 的密钥引用。切换多个站点时请取消全局变量，分别配置每个 profile。

## 推送与拉取

从笔记库根目录执行命令。示例文件为 `notes/article.md`。

```markdown
---
title: 我的文章
slug: my-note
cover: photo.png
---
![示例](photo.png)
```

```sh
colophon post push notes/article.md
colophon post diff notes/article.md
colophon post sync
colophon post get POST_ID
colophon post preview POST_ID
colophon post pull POST_ID notes/another.md
colophon post bind notes/renamed.md POST_ID --revision 3
cat article.md | colophon post create --stdin --title '标题'
cat article.md | colophon post update POST_ID --stdin --revision 3
cat article.md | colophon post push --stdin --base-dir .
colophon post publish ./article.md   # 发布当前站点上次同步的版本
colophon post publish --revision 4 POST_ID
colophon post unpublish POST_ID --revision 5
colophon media list
colophon media upload notes/photo.png
```

运行 `colophon post push note.md` 或 `colophon post push --stdin` 后，终端显示标题、状态、版本号、图片统计和带版本号的发布命令。图片按本地引用计数，含封面。重复引用同一张图时，第一次上传后的引用计为复用。文件没有变化时显示 `unchanged`，无需重新上传。发布命令只会发布这次推送对应的远端版本，之后修改了本地文件请重新推送。

具备 `posts:preview` 权限时，普通回显还会申请临时预览链接。签发失败不影响已保存的草稿。不要分享或记录带预览链接的回显。自动化脚本请加 `--json`，保留完整文章 JSON，跳过预览签发。

按路径发布会读取 `.colophon-sync.json` 中当前站点对应的文章 ID 和版本号。修改 Markdown 或本地图片后，请先运行 `colophon post push`。若本地有未同步修改或远端版本已变化，发布会停止并返回退出码 5。发布成功后只更新本地同步记录，原始笔记保持不变。

- YAML 可包含 `title`、`slug`、`excerpt`、`category_id`、`tag_ids`、`cover` 或 `cover_media_id`。推送只写 Markdown 草稿。图片路径相对文章文件，不能越出根目录。服务端核对转换前原图的 SHA-256。WebP 为异步生成的衍生资源，正文引用媒体的稳定公开地址。
- push 在提交副本中替换图片引用。首次成功后将站点 ID、路径、文章 ID、版本号与摘要存入 `.colophon-sync.json`。请忽略该文件和 `.colophon-sync.lock`。stdin 模式没有文件绑定，每次 push 创建新草稿。
- diff 和 sync 分别检查单篇和所有已绑定文件的变更状态。sync 只列出计划。远端改动后，请先 pull 到另一个文件比较，手动合并后再用 bind 确认基准版本。改文件名也请显式 bind。pull 拒绝覆盖未绑定或已修改的文件，不会把富文本卡片降级成纯文本。
- `--json` 输出紧凑 JSON。失败信息走 stderr。退出码 0 表示成功，2 输入或本地操作失败，3 认证或权限错误，4 未找到，5 冲突，6 网络错误，7 其他 HTTP 错误。

## Obsidian 笔记

在笔记库根目录执行 `colophon post push notes/article.md`。正文支持标准 Markdown 图片和 `![[会议图.png]]`、`![[附件/会议图.png|600]]`。双链图片按笔记所在目录、库根目录、库内唯一路径后缀的顺序查找。遇到重名请使用具体路径。代码块和行内代码保留原文。推送不保留 Obsidian 的显示宽度或别名，普通双链笔记不会展开。

Frontmatter 的 `tags` 接受单个名称或名称列表。按名称匹配站点已有标签，嵌套标签保留斜线。缺少标签时默认中止，如需创建，请使用带 `taxonomy:write` 的密钥和 `colophon post push notes/article.md --create-tags`。这会在站点创建标签，后续推送可以复用。`tags` 与 `tag_ids` 合并去重。正文里的 #话题 保持原样。

## Headless 接口

公开列表支持 `GET /api/v1/posts?fields=id,title,slug`。列表和详情返回弱 ETag，可用 `If-None-Match` 验证。管理端使用 `X-API-Key`。凭据权限与站点标识见 `GET /api/v1/admin/capabilities`。更新文章时将 revision 放进 `If-Match`，首次创建可传 `Idempotency-Key`。

预览链接在十分钟后到期。链接片段是敏感凭据，勿写入日志。外部前端将片段作为 Bearer 凭据请求同一路径，仅显示该草稿版本。外部预览页也应设置 `Cache-Control: no-store`、`X-Robots-Tag: noindex` 和 `Referrer-Policy: no-referrer`。

## 连接终端 Agent

将 MCP 客户端的 stdio 命令设为 `colophon`，参数为 `["mcp"]`。从客户端的安全环境注入站点地址与密钥。需要上传图片时，追加 `--workspace` 和允许读取的目录。该目录应只放允许公开的图片，不要授权整个用户目录。

工具会按密钥权限和启动参数裁剪。常用工具包括 `list_posts`、`get_post`、`diff_post`、`upsert_draft`、`get_preview_url`、`list_taxonomies`、`list_media`、`upload_media`。更新已有草稿需同时提供 id 和 revision。MCP 草稿工具接收 Markdown 文本，插图请先用上传工具获取 public_url。

`publish_post` 需要显式 `--allow-publish` 和发布权限。`delete_post` 需要显式 `--allow-delete` 和删除权限，只移入回收站。默认启动时两者均不可调用。收回权限后请撤销密钥并重启 MCP 客户端刷新工具清单。当前仅支持 stdio。
