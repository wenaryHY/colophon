# Colophon 性能基线 (v1.0.0)

本文档记录 Colophon v1.0.0 在最小部署环境下的体积与内存实测基线，以及底层组件的 Criterion 微基准参考数据。

## v1.0.0 体积与空闲内存（RSS）基线

### 验收标准与目标

- **最小部署内存门禁**：Linux 最小部署环境下，服务进程空闲常驻内存（RSS）**≤ 64 MB**（按 `1 MB = 1,000,000` 字节计算）。
- **长期优化方向**：将空闲 RSS 进一步压低至 20 MB 以内。

### 测量环境与采样方法

- **产物**：GitHub Actions 发布的 Linux `x86_64` 静态 musl 生产构建（无插件模式）。
- **运行环境**：Debian 12 精简容器与 WSL2 Debian。
- **采样阶段**：覆盖服务首次启动、后台发文、进程重启、访问公开首页与文章详情页；使用 `/proc/<pid>/status`（`VmRSS`）或 `benches/monitor_memory.sh` 在无并发请求的稳态下采样，数值不包含请求处理期间的瞬时峰值。

### 实测数据

| 测量项 | 实测结果 | 说明 |
|---|---|---|
| 可执行文件体积（Linux x86_64） | ~50.5 MB | 静态 musl + rustls，内嵌管理后台与默认主题 |
| 发行压缩包体积（`.tar.gz`） | ~20.4 MB | 包含可执行文件与默认配置 |
| 空载 RSS（无插件，生产模式） | 23.5～27.2 MB | Debian 12 / WSL2 Debian 连续采样区间 |
| 空载 RSS（加载示例 Wasm 插件） | 70.9 MB → 33.7 MB | 冷缓存发文后峰值 70.9 MB，重启并浏览页面后回落至 33.7 MB |

> 注：Windows 环境可使用 `benches/monitor_memory.ps1` 采集工作集内存，Linux/macOS 可使用 `benches/monitor_memory.sh`。

## 底层微基准（Criterion）

以下数据来自 2026-06-13 在本地开发环境运行的 Criterion 微基准测试，用于回归对照参考：

```bash
cargo bench -p colophon-server --bench api_benchmarks
```

### 数据库查询性能（SQLite）

| 操作 | 平均时间 | 说明 |
|---|---|---|
| 查询文章列表（20 条） | ~124 µs | `SELECT` with `LIMIT 20` |
| 按 ID 查询单篇 | ~33 µs | Indexed lookup |
| 按 slug 查询单篇 | ~30.5 µs | Indexed lookup |
| 插入单篇文章 | ~39.6 µs | `INSERT` with indexes |

### JSON 序列化性能

| 操作 | 1 条 | 10 条 | 50 条 | 100 条 |
|---|---|---|---|---|
| 序列化 | ~350 ns | ~3.3 µs | ~15.9 µs | ~32.0 µs |
| 反序列化 | ~420 ns | ~4.2 µs | ~21.7 µs | ~43.3 µs |

> 注：Criterion 报告中首次运行或跨环境对比出现的 "Performance has regressed" 仅代表与本地历史快照的相对变化。
