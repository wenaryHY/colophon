# Colophon 生态战略

> 定位：基础设施套组与生态演进的**唯一真相来源**。
> 与 `PROJECT_STATUS.md`（现状事实）、`RUNTIME_RULES.md`（协作规则）并列。
> 最后更新：2026-09-11

---

## 一、核心判断

Colophon 已经有一个**好的内核**，但还没有**基础设施**和**生态**。

两者的分界线不是功能数量，而是三件事：

1. 内核是否**可信**
2. 能力是否**外溢成契约**（可被第三方消费）
3. 别人是否能**低成本参与**

因此战略目标是：

> 从「一个 CMS 二进制」演进为「可自愈 · 可观测 · 可迁移 · 可升级的内容运行时」。

---

## 二、现状定位

| 维度 | 状态 |
|------|------|
| 内核（Axum + SQLite + Wasm 沙箱） | 扎实，安全治理有真实轨迹 |
| 产品完整度 | 高，但缺三个感知关键能力：修订历史、邮件、导入器 |
| 可观测性 | 仅 health + tracing，**无 metrics** |
| 生态 | 插件仅 `hello-world` 一个示例；MCP 仅 `post_tools` |
| 信任度 | 测试全绿、API 文档、成熟度矩阵需持续维护 |

---

## 三、基础设施套组（Infrastructure Suite）

| 组件 | 状态 | 内容 | 价值 |
|------|------|------|------|
| `colophon core` | 已有 | CMS 运行时 | — |
| `colophon-cli` | 待建 | `doctor` / `import` / `backup` / `migrate` | `doctor` 自诊断直接降低售后成本 |
| `colophon-edge` | 待建 | 内置 ACME/TLS + HTTP 缓存头 | 补齐「单二进制」叙事，去掉 Nginx 依赖 |
| `colophon-sync` | 部分 | Litestream（Docker 已有）+ 裸机链路 + S3 | 数据安全是自托管者第一焦虑 |
| `colophon-observe` | 待建 | `/metrics`（Prometheus）+ 审计日志 | 自托管者要接 Uptime Kuma / Grafana |
| `colophon-desk` | 实验性 | Tauri 写作端 | 保持 experimental，不提前投入 |

---

## 四、内核功能补全（按 ROI 排序）

| 序号 | 能力 | 依据 |
|------|------|------|
| 1 | Post Revisions | 调研已完成，全量快照，约 1 天工作量，产品完整感性价比最高 |
| 2 | 邮件发送（`lettre`） | 架构图已画 Email 但无依赖。解锁密码找回、评论通知、Webhook 告警 |
| 3 | 内容导入器 | WordPress XML / Ghost JSON / Markdown。迁移成本 = 增长率天花板 |
| 4 | MCP tools 扩展 | 目前仅 `post_tools`。补齐后「AI 原生 CMS」是真实差异化 |
| 5 | 2FA（TOTP） | API Key 已有，但管理员账号仅密码一道防线 |

---

## 五、生态飞轮

```mermaid
flowchart LR
    DEV[开发者<br/>插件/主题作者] -->|贡献扩展| CORE[Colophon Core<br/>可信内核]
    HOST[自托管者<br/>VPS/Docker/NAS] -->|部署反馈| CORE
    CORE -->|分发内容| READ[读者<br/>RSS/SEO/静态导出]
    CORE -->|转化付费| BIZ[商业闭环<br/>Managed 托管/分成]
    DEV -.市场供给.-> HOST
    READ -.口碑回流.-> BIZ
```

当前飞轮转不起来的卡点：**开发者入口（SDK + 文档）和自托管入口（1-Click + 导入器）都是空的**。

### 关键洞察

> 生态不是自己写更多功能，而是**降低别人参与的门槛**。

必需的四件套：

- **Wasm 插件 SDK**（Rust crate + 脚手架 + Hook 文档）——没有它，Extism 沙箱只是内部能力，不是平台
- **Registry**（静态 JSON index 起步即可）+ `colophon plugin install`
- **文档站**（英文）——生态的前置条件
- **主题/插件签名**——为未来市场分成打底

---

## 六、执行顺序

```mermaid
flowchart TD
    P0[P0 硬化<br/>测试全绿 · API 文档 · 成熟度矩阵] --> P1[P1 可信基础设施<br/>Revisions · 邮件 · metrics · ACME · doctor]
    P1 --> P2[P2 内容流通<br/>导入器 · 自更新]
    P2 --> P3[P3 生态开放<br/>Wasm SDK · Registry · 文档站]
    P3 --> P4[P4 商业闭环<br/>Managed 托管 · 市场]
```

排序理由：

- **P0** 是内部自查已定的前提，不可跳过
- **P1** 每一项都直接服务「不做售后」：用户可自诊、可观测、数据不丢
- **P2** 的导入器是唯一能实质改变增长曲线的杠杆
- **P3 之前不要碰市场**——没有供给方（SDK + 文档），市场是空货架

---

## 七、既有决策（不得推翻）

以下结论已在内部文档中论证过，后续规划默认继承，如需变更必须先显式提出：

| 决策 | 结论 | 出处 |
|------|------|------|
| 托管模型 | 单租户（Ghost(Pro) 模型），**明确不做多租户**，MRR 未过 $10k 不考虑 | `docs/private/tenant-model-comparison.md` |
| Post Revisions | 全量快照方案，存 `content_html`，默认保留 10 版，FIFO 清理 | `docs/private/post-revisions-analysis-2026-06-08.md` |
| ACME 自动 HTTPS | 排入 v1.1，非当前最紧急 | `docs/private/business-strategy-2026-06-08.md` |
| 商业化路径 | 内容营销 → DO Marketplace → 主题变现 → Open Core | `docs/private/business-strategy-2026-06-08.md` |

---

## 八、约束前提

本战略服从以下真实约束（solo dev）：

- 不做售后 → 产品必须极度自助（`doctor`、自诊断、完善文档）
- 不想跟人打交道 → 排除托管咨询类服务
- 没钱 → 排除付费推广，以内容为唯一杠杆
- 一个人的精力只能做好一件事 → 让 VPS 承担隔离责任，不自己写多租户中间件

---

## 九、文档导航

- 现状事实：`PROJECT_STATUS.md`
- 协作规则：`RUNTIME_RULES.md`
- 架构决策：`architecture-decisions.md`
- 内部调研：`docs/private/`
