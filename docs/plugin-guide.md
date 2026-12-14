# WebAssembly Plugin Development Guide

Colophon plugins are compiled WebAssembly (`.wasm`) modules executed inside an **Extism** sandbox with WASI enabled. You can add, enable, or disable plugins at runtime without recompiling the main `colophon` server binary.

## How Plugins Are Discovered

At startup, `PluginLoader` scans subdirectories under `plugins/`. Each plugin directory must contain:

- `plugin.toml` — manifest describing metadata, engine compatibility, hooks, and settings.
- `plugin.wasm` — compiled WebAssembly module (loaded when the plugin is enabled).

The manifest's `[plugin].id` field **must match the directory name exactly** (for example, `plugins/hello-world-a3f9b2c1/` → `id = "hello-world-a3f9b2c1"`). Mismatches and plugins whose `[engine].colophon` semver constraint does not match the running server version are skipped with a log warning.

## Sandbox Permissions and Resource Limits

Every Wasm plugin runs isolated via `extism::Manifest` (`crates/colophon-core/src/modules/plugin/sandbox.rs`):

| Resource / Permission | Limit / Policy |
|---|---|
| Network access | Disabled (`allowed_hosts` is empty) |
| Host filesystem access | Disabled (`allowed_paths` is empty) |
| Memory limit | 10 MiB (`160` Wasm pages × 64 KiB) |
| Execution timeout | 5 seconds per hook call (enforced by both Extism and Tokio) |
| Maximum response payload | 1 MiB (`1,048,576` bytes) |

## Full Example: `hello-world-a3f9b2c1`

The repository includes a working reference plugin at `plugins/hello-world-a3f9b2c1/`.

### Directory structure

```text
plugins/hello-world-a3f9b2c1/
├── Cargo.toml
├── plugin.toml
├── plugin.wasm
├── src/
│   └── lib.rs
└── static/
```

### `plugin.toml`

```toml
[plugin]
id = "hello-world-a3f9b2c1"
title = "Hello World"
version = "0.1.0"
description = "Wasm 插件示例：拦截 post.before_save Filter 钩子，修改标题和正文"
author = "Colophon Team"

[engine]
colophon = ">=1.0.0"

[hooks]
listen = [
  { event = "post.before_save", type = "filter" }
]

[[settings]]
key = "greeting_target"
label = "问候对象"
type = "text"
default = "World"
description = "hello_world 模板函数的默认参数"

[admin]
enabled = true
entry = "settings.html"
```

Manifest sections:

- **`[plugin]`** — identity and metadata; `id` must match the plugin directory name.
- **`[engine]`** — semver requirement for the host `colophon` version (e.g. `>=1.0.0`).
- **`[hooks].listen`** — list of `{ event, type }` entries the plugin handles (`type` is `"filter"` or `"action"`).
- **`[[settings]]`** — user-configurable fields surfaced in the admin panel (`key`, `label`, `type`, `default`, `description`).
- **`[admin]`** — controls whether the plugin settings entry is shown in the admin panel.

### `Cargo.toml`

```toml
[workspace]

[package]
name = "hello-world-wasm"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
extism-pdk = "1"
log = "0.4"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

### Exported Function: `handle_hook`

When a plugin is enabled, Colophon compiles `plugin.wasm` and verifies that it exports `handle_hook`. Every hook invocation passes a JSON string and expects a JSON string response:

**Request (`HookRequest`)**:

```json
{
  "hook_name": "post.before_save",
  "data": { ... }
}
```

**Response (`HookResponse`)**:

```json
{
  "modified_data": { ... },
  "error": null
}
```

Example implementation in `plugins/hello-world-a3f9b2c1/src/lib.rs`:

```rust
use extism_pdk::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct HookRequest {
    hook_name: String,
    data: serde_json::Value,
}

#[derive(Serialize)]
struct HookResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    modified_data: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[plugin_fn]
pub fn handle_hook(input: String) -> FnResult<String> {
    let request: HookRequest = match serde_json::from_str(&input) {
        Ok(r) => r,
        Err(e) => return Err(WithReturnCode(extism_pdk::Error::msg(e.to_string()), 1)),
    };

    match request.hook_name.as_str() {
        "post.before_save" => handle_post_before_save(request.data),
        _ => Ok(serde_json::to_string(&HookResponse {
            modified_data: None,
            error: Some(format!("unknown hook: {}", request.hook_name)),
        })
        .unwrap()),
    }
}
```

### Building `plugin.wasm`

Compile with the `wasm32-wasip1` target and place the output as `plugin.wasm` in the plugin directory:

```bash
rustup target add wasm32-wasip1
cd plugins/hello-world-a3f9b2c1
cargo build --target wasm32-wasip1 --release
cp target/wasm32-wasip1/release/hello_world_wasm.wasm plugin.wasm
```

## Hook System: Filter vs Action

| | Filter (`type = "filter"`) | Action (`type = "action"`) |
|---|---|---|
| **Execution** | Synchronous, in priority order | Spawned as a non-blocking `tokio` task |
| **Can mutate data?** | Yes — return updated `modified_data` | No — `modified_data` is not applied to the request |
| **Failure behavior** | Aborts the operation and rolls back | Logged and tracked; does not block the HTTP response |
| **Timeout** | 5 seconds | 5 seconds |
| **Tracking** | Logged under `module = "wasm"` | Tracked by `ActionRegistry` (`module = "action_registry"`) |

## Enabling and Disabling in the Admin Panel

Plugins are persisted in the `plugin_status` database table and toggled from **Plugins** in the admin panel without restarting the server:

- **Enable**: `PluginManager::toggle` compiles `plugin.wasm`, verifies `handle_hook`, and registers the hooks listed in `plugin.toml`. If compilation or verification fails, the plugin stays disabled and an error is logged.
- **Disable**: Unregisters all hooks for that plugin immediately; any in-flight hook calls finish safely with their compiled module snapshot.

## Debugging Tips

- **Discovery & loading**: check logs for `module = "plugin"` to spot `id` mismatches, missing `plugin.toml`, or version check failures.
- **Wasm runtime & timeouts**: check `module = "wasm"` for compilation errors, missing `handle_hook` exports, or 5-second timeout warnings.
- **Async action lifecycle**: check `module = "action_registry"` for `spawned`, `running`, `done`, `failed`, or `timeout` events.

## Next Steps

- Inspect [plugins/hello-world-a3f9b2c1](../plugins/hello-world-a3f9b2c1/) as a starting template.
- Read the [Architecture Overview](./architecture.md) to see where Filter and Action hooks run in the request lifecycle.
- See the [Webhook Guide](./webhook-guide.md) for HTTP-based event notifications.
