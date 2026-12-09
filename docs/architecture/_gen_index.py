#!/usr/bin/env python3
"""Generate index.html + README.md from _edit_urls.json for architecture diagrams."""
import json
from pathlib import Path

BASE = Path(__file__).parent
with open(BASE / "_edit_urls.json", "r", encoding="utf-8") as f:
    urls = json.load(f)

diagrams = [
    ("01-overall-architecture", "01 - 整体架构图",
     "7 层视图：客户端 → Axum 入口 → 中间件链 → 路由分发 → 业务模块 → 共享基础设施 → 数据/存储 → 后台任务。总览全局。"),
    ("02-request-pipeline", "02 - 请求管道图",
     "6 阶段泳道：入口 → 中间件链 → 路由匹配 → handler+service → Hook 触发 → 渲染+响应。以 GET /posts/{slug} 为例。标注了 P0-1 / P1-2 问题点。"),
    ("03-plugin-system", "03 - 插件系统图",
     "5 部分：发现+加载 → HookRegistry 分发(filter/best_effort/action) → WASM 沙箱(spawn_blocking, 5s 双重超时, 10MB 内存上限) → Hook 事件目录 → WebhookDispatcher。"),
    ("04-auth-security", "04 - 认证与安全图",
     "5 部分：凭据提取 → 登录/注册/刷新/登出流程 → 安全机制(Argon2id, HS256 JWT, token_version, rate limit) → 角色模型 → DB 表。标注 P0-2 refresh token family 重放检测缺失。"),
    ("05-theme-engine", "05 - 主题引擎图",
     "5 部分：主题包结构 → 渲染管道 → 渲染+输出(fuel, before_render hook, CSP nonce) → 三层缓存 → 安全(路径穿越三重防御)。标注 P1-2 同步 canonicalize。"),
    ("06-data-layer", "06 - 数据层图",
     "6 部分：连接池+PRAGMA → 核心表结构 → 备份(BackupStorageBackend trait) → FTS5 流程 → WebP worker → 26 条迁移时间线。标注 P1-1 池/VACUUM、P2-8 m018 无回填。"),
]

# ---- index.html ----
html_parts = [
    '<!DOCTYPE html>',
    '<html lang="zh-CN">',
    '<head>',
    '<meta charset="UTF-8">',
    '<meta name="viewport" content="width=device-width, initial-scale=1.0">',
    '<title>Colophon 架构文档索引</title>',
    '<style>',
    '  body { font-family: -apple-system, "Segoe UI", Roboto, "Noto Sans SC", sans-serif; max-width: 960px; margin: 0 auto; padding: 2rem 1.5rem; color: #1a1a1a; line-height: 1.6; }',
    '  h1 { border-bottom: 2px solid #333; padding-bottom: .5rem; }',
    '  .card { border: 1px solid #ddd; border-radius: 8px; padding: 1.25rem 1.5rem; margin: 1rem 0; background: #fafafa; }',
    '  .card h2 { margin-top: 0; font-size: 1.2rem; }',
    '  .card p { color: #555; font-size: .95rem; }',
    '  a.btn { display: inline-block; padding: .5rem 1rem; margin: .25rem .5rem .25rem 0; border-radius: 4px; text-decoration: none; font-size: .9rem; font-weight: 600; }',
    '  a.view { background: #2563eb; color: #fff; }',
    '  a.view:hover { background: #1d4ed8; }',
    '  a.edit { background: #fff; color: #2563eb; border: 1px solid #2563eb; }',
    '  a.edit:hover { background: #eff6ff; }',
    '  .note { background: #fef3c7; border: 1px solid #fcd34d; border-radius: 6px; padding: .75rem 1rem; margin: 1rem 0; font-size: .9rem; }',
    '  .report { background: #ecfdf5; border: 1px solid #6ee7b7; border-radius: 8px; padding: 1.25rem 1.5rem; margin: 1.5rem 0; }',
    '  .report h2 { margin-top: 0; }',
    '</style>',
    '</head>',
    '<body>',
    '<h1>Colophon 架构文档索引</h1>',
    '<p>本目录包含 Colophon 项目的架构梳理成果：6 张 draw.io 架构图 + 1 份针对性优化报告。</p>',
    '<div class="note">',
    '  <strong>⚠️ PNG 导出说明：</strong>draw.io 桌面版 CLI 在当前沙箱中因 mojo IPC 权限限制无法导出 PNG。',
    '  请通过下方「在线查看」按钮在浏览器中打开图表，或用 draw.io 桌面版直接打开对应的 <code>.drawio</code> 源文件。',
    '</div>',
    '<h2>架构图（6 张）</h2>',
]

for key, title, desc in diagrams:
    url = urls.get(key, "#")
    html_parts.append(f'<div class="card">')
    html_parts.append(f'<h2>{title}</h2>')
    html_parts.append(f'<p>{desc}</p>')
    html_parts.append(f'<a class="btn view" href="{url}" target="_blank" rel="noopener">🌐 在线查看 / 编辑</a>')
    html_parts.append(f'</div>')

html_parts.extend([
    '<div class="report">',
    '  <h2>📋 针对性优化报告</h2>',
    '  <p><a href="./OPTIMIZATION_REPORT.md"><strong>OPTIMIZATION_REPORT.md</strong></a> — 由 researcher 深度审查 53 个源文件后产出，按 P0/P1/P2/P3 分级，每条含 file:line 引用与修复代码示例。</p>',
    '  <ul>',
    '    <li><strong>P0 ×2</strong>：HTML 注入（span/mark style）、refresh token family 重放检测缺失</li>',
    '    <li><strong>P1 ×4</strong>：SQLite 写入并发（池/VACUUM）、主题渲染热路径同步 canonicalize、replace_tags N+1、媒体列表动态 SQL+LIKE</li>',
    '    <li><strong>P2 ×10</strong>：含 OpenAPI 仅 6 路径、FTS5 软删除触发器、reqwest TLS 混用、m018 无回填等</li>',
    '    <li><strong>P3 ×10</strong>：代码风格/小优化</li>',
    '  </ul>',
    '</div>',
    '<hr>',
    '<p style="color:#888;font-size:.85rem;">本索引由 <code>_gen_index.py</code> 自动生成。源文件：6 个 <code>.drawio</code> + <code>OPTIMIZATION_REPORT.md</code>。</p>',
    '</body>',
    '</html>',
])

(BASE / "index.html").write_text("\n".join(html_parts), encoding="utf-8")
print("index.html written:", len("\n".join(html_parts)), "chars")
