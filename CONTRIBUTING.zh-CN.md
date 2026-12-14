# Colophon 贡献指南

**[English](CONTRIBUTING.md)** | **[中文](CONTRIBUTING.zh-CN.md)**

感谢关注 Colophon，欢迎任何形式的贡献。

## 新手友好任务

可以在 [Issue 列表](https://github.com/wenaryHY/colophon/issues) 中筛选带有 `good first issue` 标签的任务。适合作为起步的改动包括：

- 修正拼写错误或改进错误提示
- 补充缺失的中英文国际化翻译（i18n）
- 为尚未覆盖的函数补充单元测试
- 完善文档与代码注释

如果不确定某项改动是否合适，可以先新建一个 Issue 讨论。

## 环境准备

本地开发需要以下环境：

- Rust 1.94 及以上版本
- Node.js 22.12 及以上版本
- SQLite 3

克隆仓库并安装依赖：

```bash
git clone https://github.com/wenaryHY/colophon.git
cd colophon
npm install
npm ci --prefix src/admin/ui
```

## 开发与构建流程

日常开发可以直接在根目录同时启动后端服务与前端 Vite 开发服务器：

```bash
npm run dev
```

如果需要分开运行，也可以在两个终端里分别执行：

```bash
# 启动后端
cargo run -p colophon-server --bin colophon

# 启动管理后台前端
npm run dev --prefix src/admin/ui
```

生产环境构建：

```bash
npm run build --prefix src/admin/ui
SQLX_OFFLINE=true cargo build --locked --release -p colophon-server --bin colophon
```

管理后台的静态资源会在 `cargo build` 阶段嵌入二进制文件，因此在首次构建或修改管理后台代码后，必须先执行 `npm run build --prefix src/admin/ui`。

运行测试与静态检查：

```bash
# 后端测试
cargo test --workspace

# 前端测试与构建检查
npm test --prefix src/admin/ui
npm run build --prefix src/admin/ui

# Rust 与前端静态检查
cargo clippy --workspace -- -D warnings
npm run lint --prefix src/admin/ui

# 本地全量验收
npm run verify
```

## 编码规范

### 函数长度

单个函数（不含注释和空行）不超过 40 行。函数短小更容易测试、排查和阅读；逻辑过长时请拆分为职责明确的子函数。

### 命名原则

命名按“正确性 > 准确性 > 一致性”的顺序衡量。名称应当准确表达用途、返回值与副作用，宁可写得长一点，也不要为了省字而含糊不清。

- 推荐：`validateThemeSlugIsInstalledAndSafeForPreviewRendering`
- 避免：`data`、`item`、`result`

### 禁止魔术数字

业务中的数字常量都需要显式命名，不要直接写 `if attempts > 5`，应改为声明 `const MAX_LOGIN_ATTEMPTS: i32 = 5;` 后再引用。

### 国际化（i18n）

所有面向用户的界面文案都必须通过 i18n 系统同时提供中文和英文，不要在代码里硬编码可见文本。

### 后端独立校验

后端必须对所有传入数据独立执行校验、清洗和鉴权。前端校验只用于改善交互体验，不作为安全边界；每个接口都需要验证登录状态、参数约束和资源归属。

## Rust 规范

- 可替换组件（数据库、存储、协议等）优先使用 trait 加泛型的编译期多态，非必要不引入 `Box<dyn Trait>`。
- 服务端需要直接面对不可信的外部请求，默认禁止使用 `unsafe`。如果确有必要，请在 PR 描述中说明原因与安全边界。
- 提交前必须通过 `cargo clippy --workspace -- -D warnings`，不留警告。

## 前端规范

- 禁止使用 `any`，未知类型请使用 `unknown` 并通过类型收窄处理。
- 管理后台需要兼容 320px 视口宽度，布局优先使用相对单位，并在 320px、768px、1280px 三个断点下验证。触摸屏上的关键交互不要依赖悬停（hover）触发。

## 测试要求

- 新增功能需附带覆盖主路径和至少一个边界条件的测试。
- 修复 Bug 需补充能复现原问题的回归测试。

## 提交信息与分支命名

提交信息支持中文或英文，保持中性简洁，不要包含 AI 工具名称，标题行控制在 72 个字符以内：

```text
<type>: <简短说明>
```

示例：`feat: add slug collision detection`、`fix: 修复 IME 输入时光标位置问题`。

分支名统一使用全小写加连字符的 `type/description` 格式：

| 类型 | 用途 |
|---|---|
| `feat` | 新功能 |
| `fix` | 修复问题 |
| `refactor` | 代码重构 |
| `docs` | 文档修改 |
| `chore` | 构建、CI 或工具配置 |
| `test` | 新增或修改测试 |

示例：`feat/slug-editor`、`fix/ime-cursor`、`refactor/auth-middleware`。

## AI 辅助说明

开发过程中可以使用 AI 工具，但提交者必须理解自己提交的每一行代码。如果使用了 AI 辅助，请做到以下几点：

1. 在 PR 描述中如实说明哪些部分借助了 AI 工具以及使用方式。
2. 评审过程中被问到任意代码细节时，能够清楚解释其逻辑。
3. 提交前清理掉 AI 自动生成的冗余注释、虚构引用或工具标记。
4. 重点复查错误处理和边界条件，避免引入隐蔽问题。

## Pull Request 检查清单

代码质量：
- [ ] 所有函数不超过 40 行
- [ ] 无魔术数字，常量均已命名
- [ ] 后端对所有输入执行独立校验
- [ ] 所有面向用户的文本均已支持中英文 i18n

技术标准：
- [ ] Rust 代码无未经说明的 `unsafe`，且通过 `cargo clippy --workspace -- -D warnings`
- [ ] TypeScript 代码不含 `any`
- [ ] 界面在 320px 宽度下正常可用（如涉及前端改动）

测试与安全：
- [ ] 已补充对应测试，且 `cargo test --workspace` 通过
- [ ] `npm run build --prefix src/admin/ui` 构建通过
- [ ] 未提交任何密钥、Token 或 AI 工具痕迹

## 常见退回修改项

| 常见问题 | 修改方式 |
|---|---|
| 缺少 i18n | 通过 `t()` 与 i18n 词典补全中英文 |
| 后端直接信任前端输入 | 在服务端补充独立的参数校验与鉴权 |
| 函数过长 | 拆分为多个职责清晰的子函数 |
| 命名不清晰 | 改用能准确说明用途的完整名称 |
| 引入不必要的依赖 | 优先使用标准库或现有依赖 |
| 移动端布局错乱 | 调整响应式样式并在 320px 宽度下验证 |

以上情况并非直接拒收，我们会在 PR 评审中协助你完成调整。

## 获取帮助

- 遇到具体问题可以在 [Issues](https://github.com/wenaryHY/colophon/issues) 提问
- 方案讨论可以发到 [Discussions](https://github.com/wenaryHY/colophon/discussions)
- 实现细节可参考仓库中已有的同类模块

## 许可证

向本仓库提交贡献，即表示你同意将贡献内容基于 [GNU Affero General Public License v3.0](LICENSE)（AGPLv3）开源发布。
