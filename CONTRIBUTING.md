# Contributing to Colophon

**[English](CONTRIBUTING.md)** | **[中文](CONTRIBUTING.zh-CN.md)**

Thank you for your interest in Colophon. All forms of contribution are welcome.

## Good First Issues

Browse issues labeled `good first issue` in the [issue tracker](https://github.com/wenaryHY/colophon/issues). Good places to start include:

- Fixing a typo or improving an error message
- Adding missing English or Chinese i18n translations
- Writing unit tests for uncovered functions
- Improving documentation and code comments

If you are unsure whether a change fits the project, open an issue to discuss it first.

## Prerequisites

- Rust 1.94+
- Node.js 22.12+
- SQLite 3

Clone the repository and install dependencies:

```bash
git clone https://github.com/wenaryHY/colophon.git
cd colophon
npm install
npm ci --prefix src/admin/ui
```

## Development Workflow

Run both the backend server and the frontend Vite dev server together from the repository root:

```bash
npm run dev
```

Or run them separately in two terminals:

```bash
# Backend
cargo run -p colophon-server --bin colophon

# Admin UI
npm run dev --prefix src/admin/ui
```

Production build:

```bash
npm run build --prefix src/admin/ui
SQLX_OFFLINE=true cargo build --locked --release -p colophon-server --bin colophon
```

The admin UI assets are embedded during `cargo build`, so run `npm run build --prefix src/admin/ui` before your first build and after any change to the admin UI code.

Tests and linting:

```bash
# Backend tests
cargo test --workspace

# Frontend tests and build check
npm test --prefix src/admin/ui
npm run build --prefix src/admin/ui

# Rust and frontend lint
cargo clippy --workspace -- -D warnings
npm run lint --prefix src/admin/ui

# Full local verification suite
npm run verify
```

## Coding Principles

### Function Length

Keep every function within 40 lines (excluding comments and blank lines). Shorter functions are easier to test, debug and review; split larger functions into smaller units with clear responsibilities.

### Naming

Priority: **Correctness > Precision > Consistency.** Names should clearly describe purpose, return value and side effects. Prefer a longer accurate name over a vague short one.

- Prefer: `validateThemeSlugIsInstalledAndSafeForPreviewRendering`
- Avoid: `data`, `item`, `result`

### No Magic Numbers

Name all numeric constants explicitly. Instead of `if attempts > 5`, declare `const MAX_LOGIN_ATTEMPTS: i32 = 5;`.

### Internationalization

All user-facing text must support both English and Chinese through the i18n system. Never hardcode visible UI strings.

### Backend Input Validation

The backend must independently validate, sanitize and authorize all incoming data. Frontend validation improves UX only and is not a security boundary. Every endpoint must check authentication, input constraints and resource ownership.

## Rust Guidelines

- Prefer traits and generics (compile-time polymorphism) for swappable components such as databases, storage or protocols; avoid `Box<dyn Trait>` unless necessary.
- Avoid `unsafe`. Colophon serves untrusted external requests; if `unsafe` is genuinely required, document the reason and safety invariants in your PR.
- `cargo clippy --workspace -- -D warnings` must pass with zero warnings before submission.

## Frontend Guidelines

- Avoid `any`; use `unknown` with proper type narrowing.
- The admin panel must work cleanly at a 320px viewport width. Use relative units, verify layouts at 320px, 768px and 1280px, and do not rely on hover states for essential touch interactions.

## Testing Requirements

- New features must include tests covering the main path and at least one edge case.
- Bug fixes must include a regression test that reproduces the original issue.

## Commit Messages and Branch Naming

English or Chinese commit messages are welcome. Keep them neutral without AI tool names, and keep the subject line within 72 characters:

```text
<type>: <brief description>
```

Examples: `feat: add slug collision detection`, `fix: 修复 IME 输入时光标位置问题`.

Use lowercase kebab-case `type/description` for branch names:

| Type | Purpose |
|---|---|
| `feat` | New features |
| `fix` | Bug fixes |
| `refactor` | Code refactoring |
| `docs` | Documentation only |
| `chore` | Build, CI or tooling |
| `test` | Adding or updating tests |

Examples: `feat/slug-editor`, `fix/ime-cursor`, `refactor/auth-middleware`.

## AI Assistance Policy

You may use AI tools, provided you understand every line you submit. When AI assistance is used:

1. Disclose in your PR description which parts used AI tools and how.
2. Be ready to explain any part of the submitted code during review.
3. Remove AI-generated boilerplate comments, fictional references or tool-specific markers before submitting.
4. Review error handling and edge cases carefully before opening the PR.

## Pull Request Checklist

Code quality:
- [ ] All functions are 40 lines or fewer
- [ ] No magic numbers; constants are explicitly named
- [ ] Backend independently validates all incoming inputs
- [ ] All user-visible text supports both English and Chinese via i18n

Technical standards:
- [ ] Rust: no unjustified `unsafe`, and `cargo clippy --workspace -- -D warnings` passes
- [ ] TypeScript: no `any` types
- [ ] Admin UI works cleanly at 320px width (when applicable)

Testing and hygiene:
- [ ] Relevant tests added and `cargo test --workspace` passes
- [ ] `npm run build --prefix src/admin/ui` succeeds
- [ ] No keys, tokens or AI tool markers committed

## Common Revision Requests

| Issue | How to resolve |
|---|---|
| Missing i18n | Add English and Chinese entries via `t()` and the i18n system |
| Backend trusts frontend input | Add independent validation and authorization on the server |
| Function too long | Split into smaller focused functions |
| Unclear naming | Use descriptive full names |
| Unnecessary dependencies | Prefer the standard library or existing dependencies |
| Broken mobile layout | Fix responsive layout and verify at 320px width |

These are not hard rejections—we will help you work through revisions during review.

## Getting Help

- Ask questions in [Issues](https://github.com/wenaryHY/colophon/issues)
- Discuss ideas in [Discussions](https://github.com/wenaryHY/colophon/discussions)
- Check existing modules in the repository for reference patterns

## License

By contributing to this repository, you agree that your contributions will be licensed under the [GNU Affero General Public License v3.0](LICENSE) (AGPLv3).
